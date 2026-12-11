# 0046 — A toolpath made of passes that know what they are

**Status:** decided, 2026-11-21; stages 0 and A1 done; 2026-11-22, drill cycles posted from the path and stage A2 done but for Scallop, and stage B done; 2026-11-23, stage C done, and a pass may say it starts clear of the part; 2026-12-11, and whether it is held to the way asked · **Milestone:** 0.12

## Question

A `Toolpath` is a flat list of moves (`path/toolpath.rs`), and a pass is only
"a link and the moves up to the next link" (`Toolpath::passes`). The strategy
that lays a pass knows a great deal about it as it writes it: whether it is a
closed ring, the level it is cut at, which side the material is on, which
picked area or hole it belongs to. None of that reaches the path, so every
later stage guesses it back from the geometry. "Closed" alone is tested five
ways: its ends within 1e-9 of each other in pass ordering and in the finishing
rings round the walls, within 1e-6 in tabs and the linker, within 1e-3 in the
holder check. The level is the first move's height; the side the material is
on is the strategy's direction, read again in feed optimisation for the whole
operation rather than for the pass. How should a path carry what its passes
are, without changing a program while it is done?

## What was decided

A path stays a flat list of moves, and keeps beside it an index of its
passes, each with what its strategy said it is. Every fact is optional, and
"not told" is read as today: from the moves. So each stage can move one reader
or one writer at a time, and a path no one has told anything is cut exactly as
before.

### The types (stage A1)

- **Storage stays flat.** `Toolpath { moves, spans }`: the moves, and `push`'s
  checks of each, are untouched; `moves()` is the same flat view the post, the
  simulator, the checks, the app and the tests read.
- **A span a pass**, `PassSpan { join, body, way_in, facts }`: the moves that
  get the tool to the pass, the pass's own moves, how it got there, and what it
  is. The spans are contiguous and in order, from the first move to the last.
- **Facts**, each `Option`, `None` meaning not told:
  - `closed`: the cutting part ends where it starts;
  - `lay`: `OverPart`, `AtLevel(z)` or `Other`, over the part, round it at a
    level, or neither;
  - `hand`: `Left` or `Right`, the side the material being cut is on, seen
    from above, as cut (not `Side`, which Scallop's ordering and adaptive
    clearing already use for other things);
  - `target`: the index of the picked area or hole the pass is in;
  - `starts_clear`, added after stage C: the pass's first point is a gap
    over the part its strategy set, and it cuts nothing until it goes on
    from there, as a drilled hole's R plane (below);
  - `held_to_way`, added 2026-12-11: whether the pass is held to the way
    its operation asks it to cut, `Some(false)` where it is laid whichever
    way the one before left the tool, as lines back and forth are (below).

  Nothing else. The study before this found no reader for a zone, a ring's
  index, a stepdown's index or the curve a pass came from, and they are left
  out until one wants them.
- **Joins**: `Head`, the moves before the first link; `Open`, today's link,
  for the linker to resolve; `Made(RampOnto | StayAtLevel | StepOver |
  Again)`, a connection a strategy makes itself; `Linked(Turn | OverPart |
  BesidePart | Level | AcrossAndDown | Lifted(Plunge | Lead | Helix |
  Ramp))`, what the linker chose. Only `Head` and `Open` are made so far; the
  rest are declared so the type is whole.
- **Writing.** `push` indexes as it goes: a link opens a pass told nothing, and
  any other move is the last pass's, or the head's. So every producer and test
  that pushes moves builds the same spans it always implied. `link_to(to,
  feed, facts)` writes the same link and tells its pass.
- **Reading.** `pass_list()` gives each pass as `PassRef { way_in,
  join_moves, body, facts }`; `passes()`, the moves cut at their links, stays
  as it was for its readers.
- **Joining paths.** `append_path(&Toolpath)` keeps the other path's spans;
  `append(&[Move])` cannot, since it is given only moves, and its passes are
  told nothing. Moves before the other path's first link carry on this path's
  last pass in both, and `append_path` drops what either said about that
  pass, which is no longer the pass either described.
- **Equality.** `Toolpath` is `PartialEq` on its moves and its spans: a path
  that has lost what its passes are is not the path it was, and a test that
  holds a transform's output to a whole path should see facts go missing.
  `same_moves` compares the moves alone, for a test that means "the same
  cut". No test changed for it: no path is told anything yet, so every span is
  what the moves imply and equal moves have equal spans.
- **Checked.** `check()` holds the index to its moves: contiguous, in order and
  ending at the last move; a head only first, with nothing before it; an open
  join exactly one link; no link inside a pass, nor in a join made or linked;
  and, while every join is a head or a link, the passes beginning exactly where
  `passes()` begins them. A run checks every operation's passes in a debug
  build, as planned, as kept clear of the holder and as linked, so every test
  that runs an operation, the golden jobs among them, holds the two to agree.
  It is a fault in camcraft, reported as one (`ToolpathError::BrokenPasses`),
  not a panic.

A transform that rebuilds a path from moves (trimming, tabs, fitting, corner
feeds, the holder, the linker) pushes them, so its output has a sound index
told nothing. That is what the stages after this one change, one transform at
a time.

### The stages

- **0. Widen the proof.** Done. Whole programs were held by checksum for three
  jobs ([decision 0043](0043-same-programs-on-any-core-count.md)), mostly at
  their defaults, and none of the settings the later stages touch were among
  them. `fixtures/jobs/passes.camcraft` holds them, on `ops_block`, `ops_2d`
  and `ops_3d`: a facing both ways; a profile with tabs round two pockets
  picked, their floors at two heights; a trace twice round a closed edge; an
  engraving; a drilling whose holder skips one of its two holes; pocket
  clearing; a parallel and a scallop on a tool whose shank meets the dome,
  smoothed, the one pulled away and the other trimmed; a scallop and a
  parallel between a Top and a Bottom; a parallel avoiding a face; a spiral,
  a radial and a morphed spiral; a flat; and two contours smoothed and slowed
  into their corners, one climbing with its ramp between levels, one both
  ways. Its programs are held on Windows and Linux.
- **A1. The types.** Done, as above. No program changed.
- **A2. Strategies say what they know**, one family a commit: each strategy
  writes its passes with `link_to` and the facts it has. Still no program
  changes, since nothing reads them. Done but for Scallop, as below.
- **B. Transforms keep them.** Each transform maps pass to pass: the pieces of
  a trimmed pass keep its lay, hand and target and are open; a pass reversed
  has its hand flipped; fitting, tabs and corner feeds keep them. The places
  that join paths by their moves move to `append_path`, or to a span-wise
  rebuild where they keep only some passes: four append a whole path's moves
  (the walls after a finish and the field and the rings below it in
  `run/operation/finishing.rs`, adaptive clearing's groups in
  `run/operation/clearing.rs`, and the open rings after the walls in
  `strategy/ramp.rs`); pass ordering (`path/ordering.rs`) appends each pass's
  moves in its new order; and the face avoided (`path/avoid.rs`), the trims
  (`path/trim.rs`) and the holder (`path/held.rs`, three) append the moves of
  the passes or pieces they keep. Done, as below.
- **C. Readers read them**, each where it guesses today, falling back to the
  guess where a pass is not told: closed in ordering, tabs, the linker and the
  holder check; the level in tabs and the linker; the hand in feed
  optimisation; the target where passes are grouped by area. These change
  programs where a guess was wrong, and each says which and why. What
  stage C must watch for:
  - **Closed ignores leads.** A 2D or circular ring with leads is told
    closed, but the pass does not end where it starts. A reader that treats
    a closed pass as free to turn round or start anywhere must look at the
    leads. The linker's ramp entry already skips the lead-in.
  - **Adaptive's level is not its first height.** Its pass says
    `AtLevel(z)`, but a helix or ramp entry starts above that level inside
    the pass. A reader using the level in place of today's first-move height
    will see a different number.
  - **A tabbed ring keeps its level.** It keeps `AtLevel` though it rises
    over the tabs, as stage B has it.

  Done, as below: the level in ordering and tabs, closed in tabs, the hand
  in corner feeds and in the linker's helix. Three of the four readers of
  closed, and the linker's level, were found to ask something else.
- **D. Joins say what they are**: strategies' own connections as `Made`, the
  linker's choices as `Linked`, and `passes()` retired for `pass_list()`.

### Stage A2, as built

A strategy tells a fact only where it is what the strategy did: a fact
worked out again from the moves inside a strategy would be the guess this
stage is to end. What it cannot say truthfully it leaves unsaid.

| Family | closed | lay | hand | target |
|---|---|---|---|---|
| Over the part: Parallel, Pencil, and through `projected::project` Project, Morph, Spiral, Radial and Morphed Spiral | as each run is | `OverPart` | not told | not told |
| Contour (`waterline`) | as each ring is | `AtLevel(z)`, the level it was found at | the part on the right where it is turned against the way it was laid, else the left; not told cut both ways | not told |
| Ramp | a wall: closed only where it is one ring started at its own level; an open ring as it is | a wall `Other`, or `AtLevel` where it is one ring at its level; an open ring `AtLevel(z)` | as Contour's, from how its rings are turned | not told |
| Pocket clearing, Flat (`pocket_clearing::Concentric`) | as each ring is | `AtLevel(z)`, the level or the flat's height | what it cuts on the right where `kept_on_right`, as `passes` winds the rings | not told |
| 2D profile and pocket (`planar`) | closed, the ring's cut back round to its start, leads aside | `AtLevel(z)`; a profile ramped round as one spiral `Other` | the wall on the right where `kept_on_right`; a profile on the outline not told | the index of its area among those cut |
| Facing | open | `AtLevel(z)` | the side not yet cut, one way; not told both ways, where a level is one pass turning back and forth | not told |
| Bore and circular (`round`) | a circular's ring closed, leads aside; a bore's helix not told | ring `AtLevel(z)`, helix `Other` | the wall on the right where `kept_on_right`, round a hole as round a boss | not told |
| Adaptive clearing | not told | `AtLevel(z)` | not told | not told |
| 2D chamfer | not told | `Other` | the part's side, as each edge is turned | not told |
| Trace | closed where its curve is and no stretch was left out | `Other` | not told | not told |
| Engrave, slot, thread | not told | `Other` | not told | not told |
| Drilling | not told | `Other` | not told | the hole's index |

Where a strategy goes on into a pass without a link, the pass before it is
told only what is true of both:
- a ring that `Emit` ramps down onto from the one above;
- an adaptive pass stayed down to.

Such a pass is not one closed ring at one level (`Toolpath::tell`, the setter
for a pass already written). Ramp's open rings are joined to its walls by
`append_path`, which keeps them.

Not told, and why:
- **Pencil's side.** It turns a line to have its higher side on a hand only
  where the line leans, and Emit orders lines told alike, so a line with no
  lean would be told a side it was not given.
- **Adaptive's side and whether a pass closes.** Its passes are steered step
  by step, and cut back conventional both ways.
- **Trace's, slot's, engrave's and thread's side.** A compensated trace, a
  slot's middle and an engraving's flank meet material on both sides or on
  one the strategy does not name.
- **Targets beyond the drilling's holes and the 2D areas.** No other
  strategy keeps an index of what was picked as it writes passes.
- **Scallop.** Left for last, while its ground is rebuilt elsewhere.

Tests: each family's tests hold its passes to what it tells
(`a_pass_says_its_level_and_side` for facing,
`a_ring_says_its_level_and_side` for Contour and pocket clearing,
`a_ring_says_its_level_area_and_side` for the 2D profile,
`a_pass_says_how_it_lies_and_its_side` for bore and circular). Every
golden program is byte for byte as before on both platforms: the moves are
untouched.

### Stage B, as built

**The rule:** a transform maps pass to pass, and carries what each pass was
told. A fact it can no longer stand behind is dropped, never carried; the one
fact a transform changes, the hand of a pass it runs backwards, it says anew.
Nothing is worked out again from the moves: a transform says only what it
did, a stretch taken out, a pass turned round or lifted.

| Transform | closed | lay | hand | target |
|---|---|---|---|---|
| Pass ordering, moved (`order_passes`, `nearer_ends`) | kept | kept | kept | kept |
| Pass ordering, taken from its end | kept | kept | flipped | kept |
| Top and Bottom (`trim::within_heights`), a piece | `Some(false)` | kept | kept | kept |
| Faces avoided (`avoid::machined_only`) and the holder trimming (`held::keep_clear`, `Trim`), both `held::cut_out`, a piece | `Some(false)` | kept | kept | kept |
| The holder pulling away (`keep_clear`, `PullAway`), a pass lifted anywhere | kept | dropped, but `Other` | kept | kept |
| The holder's holes (`skip_unreached`) | kept, the hole whole or not at all | kept | kept | kept |
| Tabs (`add_tabs`) | kept | kept | kept | kept |
| Smoothing (`fit_arcs`) | kept | kept | kept | kept |
| Corner feeds (`slow_corners`) | kept | kept | kept | kept |
| The linker | kept | kept | kept | kept |

And why:
- **A pass a trim or a cut out takes nothing from is the pass**, whole, and
  keeps all it was told; one wholly taken is gone, and what it was with it.
- **A piece is what is left of a pass with a stretch taken out.** It lies as
  the pass did, cuts on the same side and is in the same area; it does not
  end where it starts. A ring cut out in one place is one piece from where
  that ends round to where it begins, its two ends met across where it was
  begun: open too. The Top and Bottom follow arcs by chords, as before, and a
  pass kept whole is the same pass within the tolerance.
- **A pass run backwards** has what it cuts on its other side. Ordering runs
  only an open pass backwards, so whether it closes stays as told, as do its
  level and area.
- **A pass pulled away** is lifted where the rest of the tool would meet the
  material: there the tool no longer rests on the part, nor keeps to one
  level, so `OverPart` and `AtLevel` are dropped. `Other`, neither, is still
  true. Its ends are lifted alike, so it closes where it did.
- **Tabs** make, end, drop and move no pass, so their passes are the
  input's one for one (`Toolpath::tell_as`, which says so as a fault,
  `BrokenPasses`, where they are not). They lift a ring over material left
  standing on its level, and a pass never starts on a tab, so it closes
  where it did and is still cut at its level.
- **Smoothing** likewise keeps every pass (`tell_as`), fitting arcs from and
  to the same points within the tolerance.
- **Corner feeds** likewise keep every pass (`tell_as`), and only feed slower.
- **The linker** keeps each pass's facts whatever way it comes to it (as
  built for drill cycles, above): staying down by a half turn, over the part,
  split where it would go into it ([decision
  0045](0045-a-gouge-check-on-the-part-itself.md)), beside it or level,
  across and down, or lifted and in by a plunge, a lead, a helix or a ramp.
  A ramp along a ring with leads replaces the lead-in, which is no part of
  the ring, and the ring is whole. `stay.rs` is untouched.
- **The places that join paths** keep their passes: the walls after a finish
  and the field and the rings below it (`run/operation/finishing.rs`),
  adaptive clearing's groups (`run/operation/clearing.rs`) and Ramp's open
  rings append paths (`append_path`), not moves; ordering, the trims, the
  faces avoided and the holder append passes or pieces with what they are.

Equality: no test that held a transform's output to a path failed, since
every such test was of paths told nothing. Each transform's new test holds a
path told everything to come through as the rule says, and `same_moves` there
holds its cut to the one the same path told nothing makes: that is what they
mean by it, the same cut, whatever is said of it. A run of the dome job
(`run::tests::what_a_pass_is_comes_through_to_the_path`) holds what pocket
clearing and parallel say of their passes to come through ordering, the
holder, smoothing and linking to the path the program is posted from. Every
golden program is byte for byte as before on both platforms.

Still told nothing on the way: the rings below a scallop's field
(`finishing::below_reach`) are cut out where the field covers them and laid
again from their points by `Emit`, which is told nothing there; whether one
closes is read from its points to lay it. Left with Scallop.

### Stage C, as built

**The rule:** a reader reads a fact where the fact is the answer to what
it asks, and works it out from the moves, as before and in one place,
only where the pass was not told. Where what a reader asks is not what a
fact says, it stays as it was, and that is written down here.

Every place that worked out one of the four from the moves, at da2533f:

| Where | What it worked out, and how | Now |
|---|---|---|
| Ordering, `Pass::depth` (`path/ordering.rs`) | the level a pass is cut at, for an operation cut in levels: its first move's height | the level told (`AtLevel`); its first height where not told |
| Ordering, `split_passes` / `reversible` | whether a pass may be taken from its other end: its first and last moves within 1e-9 | as it was: see below |
| Tabs, `loops` (`path/tabs.rs`) | the closed loops at the deepest level: runs of cuts ending within 1e-6 of their start, seen from above, all within 1e-6 of the deepest cut | a pass told closed and `AtLevel` at the deepest is one loop, its cuts, leads aside; told it is at a level and open, or closed at another level, none; any other pass, as before |
| Corner feeds, `slow_corners` (`path/corners.rs`, `run/operation.rs`) | which side each pass's material is on: the operation's direction for all its passes, none where it cuts both ways | the hand each pass is told; the operation's where not told |
| The linker's helix, `entry` / `helix_into` / `helix` (`path/linker/entry.rs`, `run/operation/link.rs`) | which way a helix turns and which side of the pass it goes down: the operation's direction (`helix_ccw`) for all its passes | the hand each pass is told, anticlockwise where its material is on its right; the operation's where not told. Not named above: found by the survey |
| The holder's trim and the faces avoided, `cut_out` (`path/held.rs`) | whether to join a ring's last piece onto its first: its last move within 1e-3 of its first | as it was: see below |
| The linker's ramp, `ramp_down` (`path/linker/entry.rs`) | whether to go round a pass or back and forth along it: its ring's end within 1e-6 of its start, seen from above | as it was: see below |
| The linker's level link, `level` (`path/linker/stay.rs`) | whether a straight level link may be made: its two ends within 1e-6 in height | as it was: see below |
| Where passes are grouped by area | | no reader: see below |

Programs: none moved. Every golden program on Windows is byte for byte as
before after each reader, and no checksum was recorded anew. The guess was
not wrong anywhere a held program goes: ordering by level is reached by no
strategy (only those finished in one go are reordered, and they have no
levels); a profile's rings, the one strategy with tabs, are what their
moves said; and every pass told a hand that meets corner feeds or a helix
in the held jobs is told the side its operation's direction winds it to,
the climbing contour's rings among them. What each reader now does that
it did not is held by a test where a pass is told one thing and its moves
would be taken for another:

- `passes_told_one_level_are_reordered_together_wherever_they_start`:
  passes told one level, each starting at another height, as adaptive
  clearing's do at the top of its helix, are one group and reordered
  together; told nothing, each is a level of its own.
- `whether_a_ring_closes_at_its_level_is_read_as_told`: a ring told closed
  at the deepest level whose last point is 1e-5 short of its first gets its
  tabs, which its moves alone do not give it; a ring that closes, told it is
  open at its level, gets none; a pass told it is at no one level, as a
  profile's spiral, has its laps looked at, as one told nothing.
- `the_side_a_pass_is_told_its_material_is_on_is_read`: of two squares cut
  the same way round in an operation that cuts both ways, the one told its
  material is on its right has its corners slowed, the one told its left
  none, whichever side the operation says.
- `a_helix_climbs_the_side_its_pass_is_told`: a pass told its material is
  on its left is gone into down a clockwise helix off its right, and one
  told its right down an anticlockwise one off its left, whichever way the
  operation turns its helixes.

Four tests that hold a transform to keep what it is told had told facts
that were not true of their moves, harmless while nothing read them: levels
`-i` on passes at another height, in ordering and tabs, and the material on
the left of rings the test cut with it on the right, in corner feeds and
the helix. Each now tells what is true of its moves; what each holds is
unchanged.

Left on what they work out, and why:

- **Ordering's other end.** What ordering asks is whether a pass's other
  end is anywhere else, so that taking it from there could be nearer: a
  pass whose moves end where they start gains nothing turned round. That is
  not whether it closes. A ring told closed with leads ends at its lead
  off, and may be nearer from there, as any open pass of an operation that
  cuts both ways may; reading `closed` would forbid that for no reason of
  its own (`a_ring_told_closed_with_leads_is_taken_from_its_nearer_end`).
- **The holder's trim and the faces avoided.** Joining the piece a ring
  ends with onto the one it starts with is right wherever the two meet,
  whatever the pass was told, and `join_ends` holds that they meet itself.
  Read, `closed` could only refuse a join that is right, of a pass told
  open whose ends meet, and cost a link; a ring told closed with leads, whose
  ends do not meet, is refused either way.
- **The linker's ramp round a pass.** Going round a pass as a helix needs
  its lap, seen from above, to end over where it starts. That is not
  `closed`, which is of the cut in three dimensions: a spiral down a wall
  does not end where it starts, but its lap is over its start, and it is
  rightly gone round.
- **The linker's level link.** A straight link at a level needs its two
  ends at one height; that is of the link it makes, not of the pass's
  level. Adaptive clearing's pass is told its level and starts above it
  (the second warning), so reading the level there would make a link that
  is not level. Where two passes are told one level and the link between
  them is level, it is the same answer.
- **The target.** Nothing after a strategy groups passes by area: areas are
  grouped where clearing is planned (`run/operation/clearing.rs`), before
  there are passes, and the one reader of a target, the drill cycles
  (`camcraft_post::op::drilled` and the drilling's report), reads it
  already.

What the decision had wrong: it counted "closed tested five ways" as five
guesses at one fact. Only tabs ask whether a pass is a ring. Ordering, the
holder's trim and the linker's ramp ask whether its two ends, or its lap's, meet,
which the moves answer exactly and the fact does not; the leads (the first
warning) are where the two part. The level the linker compares is its own
link's.

## What was found on the way

The drilling report's holes are what canned cycles are posted from
(`camcraft-session/src/post.rs`), not the path, so a hole the holder check
leaves out (`path::held::skip_unreached`) would still be drilled by a profile
with `drill_cycles = true`, though the simulator never cut it. No built-in
profile turns cycles on. `post::tests::a_hole_the_holder_skips_gets_no_cycle`
shows it, posting `G81 X-55. Y35. Z0.` for the through hole of `ops_2d` that
the drill's holder cannot go down. It is fixed below, the first use of what a
pass says it is.

## Drill cycles from the path, as built

**The rule:** a posted cycle is a pass of the path, written short. Nothing is
posted that the path does not hold.

- **A drilling says what each pass is.** Each hole is a pass written with
  `link_to` and `hole_facts(i)`: `target`, its index among the drilling's
  holes in the order drilled (`DrillReport::holes`), and `lay: Other`. `hand`
  is not told, since a hole's material is all round it; nor is `closed`,
  since a hole goes down and back up one line and is no ring either way. A
  drilling's first pass starts with its link, so it has no head; a head that
  needs telling has `Toolpath::tell`.
- **What a drilling passes through keeps its passes.** Between the strategy
  and the post a drilling meets only the holder check and the linker: it has
  no Top or Bottom trim, no faces avoided, no reordering, tabs, smoothing or
  corner feeds.
  - The holder check (`skip_unreached`) keeps a hole whole, link, moves and
    facts (`Toolpath::append_pass`), or leaves it out, link and all. It never
    shortens one: each hole is judged at its lowest point, and is drilled to
    its depth or not at all. So no fact of a kept hole stops being true.
  - The linker keeps every pass's facts. A span is made for each link once
    it is made (`Toolpath::join_from`): the moves the link wrote are the
    pass's join, named by how it was made, and the pass's own moves its body,
    byte for byte as before. `Linked::Lifted(Plunge | Lead | Helix | Ramp)`
    and `Linked::AcrossAndDown` are named in `linker/mod.rs`; for a link that
    stays down, `stay_down` returns which of `Turn`, `OverPart`, `BesidePart`
    or `Level` it made. The moves after the last pass (off it, up, up to the
    clearance height) carry on the last pass. A path told nothing is linked
    move for move as before, and every transform's output still passes
    `check()`.
  - The report says which holes were not drilled (`DrillReport::undrilled`).
    The post does not read it.
- **The post writes a cycle for a pass only where the cycle is that pass**
  (`camcraft_post::op::drilled`). Every pass that says it is a hole must be,
  move for move to within rounding, what the drilling writes for one hole
  from where it backs out to down to its bottom (the lowest it goes), pecking
  as the cycle pecks, at the cycle's feed; and after it, only up its axis. It
  must be come to straight down its axis, at rapid and then, if at all, at
  the drilling's feed. The cycle's R plane is where that rapid ends, never
  below where the drilling backs out to: the cycle rapids no further down
  than the path does, and feeds from there as the path does. Nothing on the
  way may go higher than the clearance height, from which the cycles are
  called. A pass that is no hole may only be rapids no higher than that.
  Otherwise the whole operation is posted as its moves.
- **Between holes the program and the path differ, on purpose, and that is
  held as a rule.** A cycle under `G98` returns to the height it was called
  from, the clearance height, and goes across there to the next hole; the
  path goes across lower, a safe distance over the material. Readback holds
  every crossing of a program of cycles at or above where the path goes
  across to that hole, and at or below the clearance height. Going across
  higher than the path over the same two holes is going across where the
  path checked the tool clear, and higher still, up to the clearance height,
  which is over everything; no lower, and no higher than that. A program is one or the other, not both: a cycle returns to the
  height it was started from, so after a hole posted as moves the next
  cycle's crossing height would be wherever those moves left the tool, and
  readback reads a program as cycles or as moves, not as a mix.
- **Readback holds the program to the path.** A program with cycles is read
  back against the path's holes in order: each at its pass's place, drilled to
  its pass's bottom, with no rapid below its pass's R plane into what is not
  yet drilled, across as the next point says. A cycle where the path has
  no hole, or a hole of the path with no cycle, does not read back.

What a cycle does against what the path does:

- **Plain (`G81`) and dwell (`G82`):** the same line, from R to the bottom at
  the feed. The path backs out at the retract feed where the controller
  rapids, up a hole it has just drilled. A dwell is a pause the path does not
  have: the simulator has no time. Neither changes what is cut.
- **Peck (`G83`):** the path pecks `peck` at a time from the hole's top, 2 mm
  under R, backs out to R at the retract feed and feeds back down to half a
  millimetre over the last depth. The controller pecks `Q` from R, so each of
  its depths is 2 mm shallower than the path's, rapids out to R and back
  down to a clearance its own setting gives. Both sweep the same line, from R
  to the bottom; the pecks fall at other depths, and the controller's moves
  inside the hole are faster.
- **Where the material stands above R**, as with stock left over a hole's
  rim, the path rapids down only to the safe distance above it and feeds the
  rest of the way. Before this a cycle was posted from the drilling's R, 2 mm
  over the rim, and so rapided into stock standing more than 2 mm over it:
  with 5 mm over `ops_block`'s holes, 3 mm in. That was a second hazard, apart
  from the hole left out. Its cycle is now called from where the path's rapid
  ends, `R27.` there, the safe distance over the stock
  (`post::tests::a_cycle_rapids_no_lower_than_the_path_over_stock_above_the_rim`).

Cycle programs moved by this, none of them recorded, since no built-in post
writes cycles: every hole after the first was then called from 2 mm higher
(`R24.` on `ops_2d`, where it was `R22.`), until a pass could say it starts
clear of the part (below); and a drilling under stock over its rims from
over the stock. The post crate's golden drilling
programs, whose path comes down to R at rapid, are byte for byte as before.

### A pass that starts clear of the part, as built

**What was wrong.** A drilling's pass starts at its own R plane, 2 mm over
the hole's rim. Off each hole the linker rose to a safe distance over the
higher of the material and where the tool was, crossed there, and came down
onto the next hole's R plane at the feed from the safe distance over it: 2
mm of air fed at every hole after the first, so the cycles were called from
R22 at the first hole of `ops_2d` and R24 at the rest. The linker did not
know that the pass starts in the air. None of the four facts says it:
`lay: Other` says only that a hole is at no one level.

**The fact.** A fifth, `starts_clear`: the pass's first point is a gap over
the part its strategy set, as a hole's R plane is over its rim, and it cuts
nothing until it goes on from there. It says nothing of the material over
the part: the drilling knows its rim, not the stock left standing over it,
and its gap is its own (`RETRACT_GAP`), not the operation's safe distance.
What the material asks is the linker's to measure, as always.

- **Told** by the drilling, of each hole, where it sets the start at R
  (`hole_facts`). No other strategy tells it: every other pass starts on its
  cut.
- **Kept** wherever the start is: a pass moved, kept whole by a trim or the
  holder's holes, or changed only within (tabs, smoothing, corner feeds), and
  by the linker; a ring ramped onto from the pass before, and an adaptive
  pass stayed down to, start where the pass before did, and keep what it
  said. **Dropped**, not told, wherever the start moves or is cut away: a
  pass turned round by ordering, a pulled-away pass whose start is lifted,
  and every piece a trim, the faces avoided or the holder cuts but the one
  that starts where its pass did (and that one too where a ring's last piece
  is joined onto it).
- **Read** by the linker where it comes straight down onto a pass's start
  (`down_to_feed`): onto a start told clear, the rapid comes down to the
  higher of the start and the safe distance over the material there, and
  only what is left of the way, if any, is fed. Onto any other start, as
  before, it stops the safe distance over the higher of the material and the
  start itself, and feeds the rest onto the cut. Where stock stands more than
  the safe distance over a rim, the rapid still ends the safe distance over
  the stock and the rest is fed, told or not.

**Programs.** Of the 28 held programs one moved, `sheet`'s
`top-04-block-holes.nc`: at each of its three holes after the first, the 2
mm down onto R at the plunge feed is now a rapid, `G1 Z2. F300.` become
`Z2.` with the next line's `G1 ... F300.` written there, six lines and three
moves, nothing else. The passes job's drilling has one hole left by the
holder check, and the first hole of any drilling was come down to at rapid
already. The post crate's held drilling programs, whose path comes down to R
at rapid, are byte for byte as before. `ops_block`'s drilling feeds 60 mm
where it fed 62. With cycles on, both holes of `ops_2d` are called from
`R22.` and read back against the path; under stock 5 mm over `ops_block`'s
rims both are still called from `R27.`, over the stock
(`a_cycle_rapids_no_lower_than_the_path_over_stock_above_the_rim`). Tests:
`a_pass_that_starts_clear_is_come_down_to_at_rapid` in the linker,
`only_a_piece_from_where_its_pass_started_starts_as_it_did` for the holder's
pieces, and the trim's and ordering's tests of what a piece and a pass
turned round are told.

### A pass held to the way asked, as built

**What was wrong.** The checks hold each pass of an operation asked to
climb or cut conventional to that way, and note one that spends most of
its cutting the other way (CC244, decision 0058). A grain finish is asked a
way for its turns round the steep rings; its lines over the gentle ground
go back and forth by design (decision 0067). The held grain job had 15 of
its 125 passes noted, every one a line, none true. No fact said which
passes are held to the way.

**The fact.** A sixth, `held_to_way`. Not told, a pass is held, as every
pass of an operation asked one way is laid to be, so only the strategies
whose passes are not say so: parallel's two lays (`parallel_finish_within`
and `parallel_strips`, the grain finish's lines) tell `Some(false)` of every
pass. Every transform keeps it as it keeps the rest (`..` the pass's
facts); a ring a stretch is merged into keeps it only where both said the
same, as with the hand. A pass turned round by ordering keeps it: one laid
either way is laid either way, and one held and turned round is no longer
cut the way asked, which is what the note is for.

**Read.** By the sense reading (`load::sense`), each move by its pass:
counted among the passes that cut, but held only where not told otherwise
and the operation is asked a way (`Sense::held`, the report's `held`), and
read for the way only then. The grain job's grain finish: 2 of its 125
passes held, its two turns, and 1 noted, the turn round the outside, at
99%, which is true (decision 0058). No program changes: nothing that makes
a path reads it.

### Still open

The job first had its pulled-away parallel and trimmed scallop on a 6 mm ball
whose 10 mm shank met the pocket's upright walls. Neither passed its checks:

- **Pulled away**, the parallel fell 4 mm at the cutting feed where the shank
  came off a wall's top edge (CC105, 22 such descents). Dropped as one tool,
  a flat-bottomed shank's height jumps where its edge crosses an upright
  wall, and the pulled-away pass follows the jump; a finish breaks its passes
  at a plunge when it lays them, but the holder is kept clear after that.
- **Trimmed**, after smoothing, the scallop still had the shank in the
  material on 9 moves, 0.27 mm deep (CC108).

Both are left to be looked at on their own. The job keeps the two settings
where the shank meets only the dome, whose sides are smooth: an 8 mm shank
3 mm up, the tool's centre kept within the dome's foot, the scallop's to a
millimetre past it. It pulls away 26 stretches and trims 2.
