# 0085 — An operation resolved: every value its run uses, worked out in one place

**Status:** decided, 2026-12-08: the owner's list, items 10 and 11 (one
description of each setting), the first stage. Built as far as the run reading
it for the linker, its own steps and every strategy, then the session and
the app's operation panels reading it, and the raw operation taken out of
what the run's steps are given. No program moves. · **Milestone:** 0.20.0

## Question

A job file may leave out most of an operation's settings, and decision 0047
recorded what each reads as. For many of them, though, what a file reads as
is "work it out when the job runs": a ramp feed of 60% of the cutting feed,
leads a tenth of the tool, a drill's peck of one diameter, a Top that is the
strategy's own. Those rules were spread over the accessors of
`job/linking.rs`, `job/passes.rs` and `job/heights.rs`, over the run's
`link.rs`, `clearing.rs`, `curves.rs` and `finishing.rs`, and over copies in
the session and the app. Nothing held them: a rule changed changed what job
files already written cut, and no test failed. Decision 0047 named this as
open and proposed one function that resolves an operation, and a record of
what it gives.

## What is decided

- **One function resolves an operation:** `Operation::resolve(tool, job,
  machine) -> Resolved`, in `crates/camcraft-core/src/job/resolve.rs`. It is
  called once for each operation the run plans or cuts, after its
  expressions are worked out, and `Work`, what the run's steps are given,
  holds what it gives (`Work::resolved`).
- **`Resolved` holds every value the run uses.** The tool as the rules read
  it (its diameter, radius, corner, flute length, a drill's point angle, its
  spindle's turn), which side the material is on, whether every pass cuts
  one way, the range of slopes, the boundary's margin; the feeds and spindle
  speed; the passes (stepover, stepdown, fine stepdown, stock to leave as the
  strategy uses it, cut step, tabs, finishing, smoothing, feed optimisation,
  holder); the linking (safe distance, retraction, reordering, stay-down,
  the vertical leads in and out, the level leads, entry, the linker's entry
  and whether it ramps, both helix sizes, both ramp stepdowns); the heights;
  and what only the strategy has (`Own`, one variant a strategy, each
  setting as given or what its rule gives).
- **An option left in it means off, never "work it out".** Where the part
  decides (a Top measured from the stock, a spiral's centre in the middle of
  its area, how many pecks each hole takes), the value is a named rule
  (`Bound::Own`, `Centre::AreasMiddle`, `Pecks::ByDepth`), so what a file
  means is still written down. It cannot fail: where a value cannot be had,
  a spot's depth with a tool that has no point or an engraving's depth with
  a tool that is no cone, it holds none and the run refuses the operation
  where it always did, so the first fault named is the same.
- **What is resolved is never saved** into the job or its setup. The
  fingerprint of a posted program hashes the setup as saved, and does not
  move.
- **A record holds it,** as 0047's holds the defaults:
  `crates/camcraft-core/job-resolved/version-3/<strategy>.txt`, one a
  strategy, held by `job::resolve::tests`. Each gives which settings the
  strategy uses (`StrategySpec::uses`), then what four operations resolve to
  with each reference tool the strategy accepts: one naming only its
  strategy and a tool, as a job file written by hand may; and a new one as
  the app makes it, in wood, in aluminium and in steel. The reference tools
  are 6 mm across: a flat with and without a flute length, a ball, a bull
  nose, a 90° V, a drill with and without a point angle, and a thread mill.
  Numbers are rounded to a billionth, as an expression's are, so the record
  is the same on every platform. A rule changed fails the test, with the same
  choice 0047's gives: a new format and a step that keeps old files cutting
  as they did, or a recording anew with the reason in the commit.
- **The smoothing slack is one function,** `job::total_tolerance` (the job's
  tolerance and the smoothing's on top), where the gouge check, the run's
  watch of the holder and the session's checks of the holder and the
  fixtures each had their own copy.
- **The run's result keeps what each operation resolved to**
  (`OperationResult::resolved`): what its run used, for one made, and what
  the run would use, for one left out or turned off that names a tool. The
  session reads it from there (the scorecard, the slack of the holder's and
  the fixtures' checks, the plunge check's advice, the bend limit and the
  check of it), never resolving a second time with other arguments. What
  has no run (the preset line) resolves the operation itself.
- **A panel reads it too,** resolving the operation once a frame against
  the tool chosen, or before one is chosen against a 6 mm stand-in of the
  kind the strategy takes (a 90° V for an engraving or a 2D chamfer, a
  thread mill for a thread, a flat end mill else), on the setup's machine.
  Each value left out it shows is what that gives.
- **A rule's words are kept beside it.** A rule that is a share of the tool
  or of the feed is a `job::Share`, its part and its words, and the rule
  reads its part from there (`RAMP_FEED.of(feed)`), so the number a panel
  shows and the words it says it in cannot part. The rest keep their words
  beside the rule as a constant (`SLOT_RAMP_STEPDOWN`, `PASS_EXTENSION`) or
  a function (`Reach::words`, `HelixSize::words`,
  `Operation::ramp_stepdown_words`).
- **An engraving's depth left out is one rule,** `job::engrave_depth`, worked
  on the cone the tool cuts as, as the run works it: 0.95 of how deep its
  flank reaches.

## The rules a left-out setting is worked out by

0047 lists most of them. These it lacks, and the record now holds them all:

- **Drilling.** A peck by depth left out is one diameter of the tool
  (`PECK_DIAMETERS`); without pecking by depth, a peck left out is none. A
  drill's point angle left out is 118°. A hole through, with *Break
  through*, is drilled past its far face by the break-through and the
  point's height (`break_through_depth`), except where it is spotted. A spot
  goes down until its point is as wide as asked, its depth from the point
  angle (`point_depth`), and a tool with no point cannot spot.
- **Facing.** A pass extension left out is the tool's radius: each pass's
  tool centre runs just clear of the faced area.
- **The linker's leads.** The vertical lead's radius is none for a strategy
  that links its own passes (adaptive clearing) and for a thread; for a
  finish over the part it is its lead radius (a tenth of the tool where left
  out); for the rest it is its level leads' vertical (a tenth of the tool).
  A trace's lead-in and lead-out are each that radius or none, as its
  switches say. A finish over the part leaves and joins its passes along the
  part's normal, but a trace, which follows its curve at the curve's height,
  keeps the upright lead. A profile asked to ramp has its own ramp, so the
  linker brings it straight down onto its lead; a strategy that offers no
  entry ramps; and the linker ramps only for a strategy that does not go down
  its own way (adaptive clearing, contour, ramp and slot do).
- **The ramp stepdown, three rules for one setting.** The linker's is the
  stepdown, else the tool's diameter; a slot's is the stepdown, else
  `min(0.75 flute, 0.1 diameter)`, the flute as the tool gives it or as long
  as its kind is taken to have; adaptive clearing's slot is a third of the
  tool. `Resolved` holds the first two apart, in `linking`, and a slot's in
  its own.
- **A 2D chamfer's straight leads** are a tenth of the tool.
- **The machine's top speeds**, which adaptive clearing reads where it feeds
  from the cut or keeps its holder off the material: each axis's, and its
  fastest feed, or the slower of X and Y where it gives none.
- **A bore's, a circular's and a thread's passes** are one without multiple
  passes, however many stepovers the file gives.
- **A morphed spiral's centre** left out is the point furthest inside its
  area; a spiral's or radial's, the area's middle; an outer radius of zero,
  the whole area.

## How it was built, and how it is proved

In steps, each its own commits, the golden programs held at every one
(`cargo test -p camcraft-session --lib -- --include-ignored golden::`):

0. `resolve` written from the accessors and rules there were, the record
   written, `Work` given what it resolves to, and nothing reading it. The
   rules that lived only in the run (the vertical leads, the linker's entry
   and ramp) moved into `resolve`, and `levels_2d` and `levels_3d` became
   `HeightsUsed`'s, so there is one copy of each.
1. The linker's parameters, the traverses, then the tabs, the smoothing,
   the slowing for corners and the order of the passes, read `Resolved`.
2. Each strategy, one a commit, its arm of the table of strategies matching
   `Resolved::own` and its paths reading `Resolved`: the five reviewed
   (adaptive clearing with 2D adaptive, which shares its parameters, the 3D
   spiral, the grain finish, contour, facing), then drilling, then the run's
   shared steps (which way the tool turns, the slopes, the sweep, the flats'
   levels, the holder, the steep walls) and the rest; last, the holder's
   clearing, the trim to the Top and Bottom and the steep-descent warning.
3. The session's readers and the app's operation panels read `Resolved`.
   Four places that disagreed with the run were set right: the app's
   engraving depth was 0.95 of a 90° V's radius whatever the tool; its slot
   ramp stepdown was said as a tenth of the tool and started at the whole
   diameter, the linker's rule, where a slot ramps by `min(0.75 flute,
   0.1 diameter)`; the scorecard read the stepdown as given, not as its
   strategy uses it (no figure moves: it reads only adaptive clearing,
   which always uses its stepdown); and the help on optimal load gave a
   tenth of the diameter, not the rule a new operation's comes from.
4. The raw operation taken out of `Work`. It keeps the operation's name,
   which every fault names it by, its strategy's and its tool's names, and
   whether the machine and the grain can change its moves (`machine_shapes`,
   `grain_shapes`, worked out once where `Work` is made); every value of a
   setting is `Work::resolved`, so the compiler refuses one read any other
   way. The target finders (each hole's, round wall's and slot's own top and
   bottom, a 2D outline's areas, the picked curves) are given the
   operation's name and picks (`run::Named`) and what it resolves to; the
   holder's watch and a kept result's read what the run resolves. The gouge
   check and the part as meant resolve the operation from the job, not from
   the result: they hold a result to the job as it is now, which a result
   made before the job changed is checked against. A result not made reads
   of the operation only its name and which strategy it is.
   The accessors the rules are worked out by are private to `job`, called
   by `resolve`, but for two the app reads (below).

Every value is moved as written (`0.1 * d`, not `d / 10`), in the order it
was worked, so a value is the same to the last bit. Where a rule could not be
had, the run still refuses the operation at the same point with the same
fault: a spot with a tool with no point, an engraving with a tool that is no
cone.

## Not done

- **What the run still reads of the operation itself**, outside `Work`,
  where it is unpacked: whether it is turned on, whether its strategy clears
  what is left (which orders the work before it is resolved), its picks, its
  boundary and outline (what area it is kept to), its surface groups, and
  its stock to leave where its tool is built grown by it (`cutting_tool`,
  which the app also builds without a run). The smoothing budget of a setup
  reads each operation's smoothing, as before. A result not made for an
  operation with no tool now says a spindle speed of 0 and a drilling's
  pecks, dwell and feed as none, having nothing resolved.
- **Two accessors stay public:** the stock to leave, which needs no tool
  and which the app's picks are drawn with before one is chosen, and the
  least stock to leave, a limit on what is typed, not a value a run uses.
  The smoothing is the crate's, for the setup's budget.
- **What stage 2 leaves by hand**: the serde structs (the file's format,
  held to its record), the checks that compare two settings (a fine
  stepdown under the stepdown, `slope_to` over `slope_from`, `angle_to`
  past `angle_from`, an outer radius over the inner; their words are their
  entries'), the strategies' own checks of what they cut, the panels'
  layout and the figures. The formula a new operation starts a setting at
  stays in `StrategySpec::default_expressions`, its one place; the
  reference table in docs/jobs.md lists them from there rather than the
  entries holding a copy.

## Stage 2: one entry for each setting

Built 2026-12-08 (branch `settings-entries`), for every strategy: the
settings every operation has and the five reviewed strategies' own first,
then the rest strategy by strategy. Each of an operation's settings is one
constant in `camcraft_core::job::entries`: `shared.rs` for
those every operation has (its name, picks, boundary, heights, passes and
linking), `own.rs` for each strategy's own. An entry holds the setting's
place (`passes.stepover`); which strategies have it, one entry for each
meaning where a name means different things (`passes.stepover` is a
stepover, adaptive clearing's optimal load and a 3D spiral's most apart;
`stay_down_level` is 100 for 3D adaptive and 0 for 2D); its kind (a number
with what it measures and the range a job holds it to, a choice and its
names, a switch, a group); what leaving it out means (a value, none and
what that means, a value that stands for something, as 0 for none, or a
rule, named by the function in `resolve` that works it out and said in
words, with the panel's own words for one operation where they depend on
it); each label it is shown by with its help topic; and its tab.

Read from it: the table of what a formula may set (`quantity`); the job's
checks that a number is in range, in the same order, with the same words
(`validate`, through `Entry::check`); the words a panel says for a value
left empty; the tab a check opens at; and the reference table in
docs/jobs.md, written by a test (`CAMCRAFT_RECORD_SETTINGS=1 cargo test -p
camcraft-core --lib job::entries`) and held by it.

Held to it by tests: the entries are the format record's keys for every
strategy, and say its defaults (`job-defaults/version-3.txt`); each
choice's names are serde's; one place measures one thing and is on one
tab, though its range may differ by strategy (a bore's count of stepovers
is held from 1 to 1000, a pencil's to nothing, as before); every row of every operation tab, for every strategy and with every
optional group on, is shown by a label and help its entry has, on its tab,
saying the entry's words for a value left empty; each label is its help
topic's title; the help of a setting worked out by a rule says the rule's
words; and docs/jobs.md's prose names every setting, by its place or by
its key beside what it is part of. Writing the entries found help that
named the wrong value for an empty field, a panel word that did not say
the rule, a Leads row shown for a contour's finishing passes that the run
never reads, and settings the docs never named; each is set right in the
same branch (CHANGELOG.md).
