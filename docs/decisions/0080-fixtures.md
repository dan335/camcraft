# 0080 — Fixtures: the clamps, screws, fences and vises a setup keeps clear of

**Status:** decided with the owner, 2026-12-06; every stage built the same
day: the fixture is read, checked and placed in the setup's frame, CC117
fails a program that comes within its clearance, the moves between cuts
keep clear of it, the clearings plan their passes round it, every other
operation leaves out what would come within it and says what it left
(CC249), and the app lists, places and draws it (below, "Stages"). No
program moves until a job has a fixture. · **Milestone:** after 0.16.1

## Question

A job cannot say that a clamp stands on the table. The only ways to keep a
tool off one today are an operation's *avoid* faces, which only the 3D
finishes take, which must be set again on every operation, and whose check,
CC111, does not look at rapids; and facing's held sides. Roughing, every 2D
operation, drilling, the links between cuts and the rapids know nothing of a
clamp. [Decision 0033](0033-surface-groups.md) set fixtures aside as a
setup's own, to be planned on their own, and the linker's module
(`path/linker/mod.rs`) names keeping clear of them as one more answer to its
`Clearance` question. How should a job say what stands on the table, and how
should every move keep clear of it?

## What a fixture is

A clamp, screw, fence, vise or jig standing on the table while a setup is
cut: neither part nor material. Nothing may come within its clearance: not a
cut, not a link, not a rapid, not the first move down or the last move home,
and not the tool's shank, holder or the spindle's nose.

A tool coming from above only ever meets a body's upper side, so every
fixture is held as a triangle mesh in the setup's frame, and asked the
questions the part's mesh is already asked. A box is twelve triangles; a
cylinder is a prism drawn round its circle, never inside it; a model is the
model's own mesh.

**A fixture is the setup's own.** Each setup lists its fixtures, placed as
they stand on the machine in that setup. Clamps are moved between one cut and
the next: a part clamped at its ends is cut in the middle, then clamped in the
middle and cut at the ends. That is two setups, the second starting from what
the first left ([decision 0079](0079-material-beneath-the-top.md),
`starts_from`), each with its clamps where they are while it runs. Fixtures
shared by every job on a machine, a vise bolted to the table, belong to a
machine, which camcraft does not yet describe (TODO item 13), and are not in
this design.

**Three shapes from the start: box, cylinder and model.** Most clamps,
stops and fences are near enough a box, and screws, dogs and pins a
cylinder; both are typed in seconds, with no drawing made elsewhere. A vise or
a jig with a shape of its own is one of the job's models.

**No fixture is ignored for one operation.** A fixture counts for every
operation of its setup. The one case where ignoring a clamp seems wanted is
cutting the ground the clamp stood on, and that is a second setup with the
clamp moved, which carries the material from the first. An operation that
could ignore a clamp is an operation that can run into it.

## What users of CNC routers expect of such a feature

Said plainly, from what router users ask for and are caught out by:

- **Defining a fixture means avoiding it.** A fixture that is only drawn, or
  only checked in the simulation after the paths are made, surprises people:
  they expect the paths to go round it.
- **Every move is covered.** Tall clamps hit on a rapid between cuts, or on
  the first move down or the last move home, are the classic crash, and the
  shank and holder hit a clamp a short cutter clears. The tool's height
  between cuts rises over the tallest fixture in its way by itself.
- **What is left is said.** Going round a fixture leaves material, and a
  program that leaves it silently is a part found wrong after the cut.
- **A clamp is entered in seconds, without CAD.** Having to model every clamp
  before it can be avoided is a standing complaint; a box or a post by its
  size and place is what most clamps need.
- **A changed fixture makes the program out of date.** Moving a clamp in the
  job is a change to what is cut.

## The design

### In the job file

On the setup, an optional key, which changes no format
([decision 0047](0047-a-saved-job-keeps-its-meaning.md)): a setup without it
reads as every setup did before, and no default of the format changes.
Fixtures were first released in format 3, which
[decision 0081](0081-the-post-is-the-machines.md) made for another reason.

```toml
[[setup.fixture]]
name = "left clamp"
shape = "box"
size = [40.0, 25.0]                    # along X and Y, before it is turned
angle = 15.0                           # turned about Z, degrees; 0 left out
x = { from = "min", offset = -10.0 }   # its middle 10 mm inside the stock's left side
y = { from = "at", coordinate = 30.0 } # its middle at Y30 from the work zero
top = { ref = "stock-top", offset = 18.0 }
clearance = 5.0                        # 5 mm left out

[[setup.fixture]]
name = "screw"
shape = "cylinder"
diameter = 12.0
x = { from = "max", offset = 15.0 }
y = { from = "center" }
top = { ref = "stock-top", offset = 6.0 }

[[setup.fixture]]
name = "vise"
shape = "model"
model = "vise"                         # a [[model]] of the job, where its transform puts it
```

What was settled in writing it:

- **`x` and `y` name the middle of the footprint**, so that a click on the
  stock can later set it, and so that a box turned by its angle has one
  point that does not move as it turns. They are measured against the box
  round the setup's stock blocks in the setup's frame, as the part sits on
  the machine: `center` is halfway along it, `min` and `max` an offset beyond
  its low (left, front) or high (right, back) side, less than zero inside,
  the same sign as a fixed box's place; `at` is a coordinate from the work
  zero, what the controller reads. The spelling is a fixed box's
  (`from = "min"`), but the type is its own (`FixturePlace`): a fixed box
  places its low side against its models, in model coordinates, and a
  fixture places its middle against the stock, in the setup's.
- **A box or a cylinder is a column, from its top down to the table**, the
  bottom of the setup's stock. `top` is a height as an operation's heights
  are (`HeightRef`), from the stock's top or bottom, the models', or the work
  zero (`absolute`); never the selection, which only an operation has. A top
  not above the table is refused when the setup is laid out. An arm reaching
  over the stock is entered as the ground it covers.
- **A cylinder's mesh is a prism drawn round its circle**: every side
  touches the circle at its middle, so no point of the prism is inside it,
  and it has the fewest sides, from eight, whose corners stand no more than
  the job's tolerance outside it
  (`camcraft_geom::synthetic::prism_round_circle`). Seen from above, the
  tool keeps clear of the prism, so of the circle, by at least its
  clearance.
- **A model keeps its true shape**, taken into the setup's frame as a part
  is, so a part held between a vise's jaws can be reached between them. A
  model named as a fixture may not also be one of the setup's parts, nor a
  model one of the setup's stocks is built around (the block would take in
  what stands beside it), nor one a sheet lays (a fixture stands once, where
  its own transform puts it).
- **`size` for a box, `diameter` for a cylinder**: each says what it is,
  rather than one key meaning two things.
- **Numbers are millimetres and degrees**, as every number a job file holds,
  whatever the job's `unit`, which only formulas read
  ([decision 0078](0078-variables-and-the-jobs-unit.md)). Formulas in a
  fixture's numbers come later, with the machinery the setup's other
  settings use.
- **Names are unique within the setup**, so that a check or a note can say
  which fixture it means.

### One body of knowledge, four users

New in core, in the stages that follow: `Fixtures`, built once for a setup
from its placed fixtures (`Prepared::fixtures`), kept apart from the part, so
that the part's shadow, its heights, the gouge check and "where the tool
leaves the part" stay exactly as they are. With no fixtures it is empty and
no code path changes: no posted program moves.

It answers with what already exists for the part, the tool grown by the
clearance and carrying its shank, holder and nose (`Assembly::of(..).body(..)`,
`cutter/assembly.rs`): at each height, where the tool's centre may not be
(`LevelReach::grouped` with `with_body`, `strategy/reach.rs`); and for drops
and exact moves, `Group` and `Seat` with an `Allowance`
(`cutter/surfaces.rs`), `KeepOut` (`cutter/keep_out.rs`) and
`HeldDrop::over_part` (`path/held.rs`) for the holder on a mesh.

1. **Moves between cuts.** One more `Clearance`
   (`path/linker/clearance.rs`) wrapped round those a run builds today: a
   lift rises over any fixture its way crosses, and a link that would stay
   down within a clearance is lifted. The first move down, a tool change and
   the last move home go no lower than the tallest fixture plus its
   clearance.
2. **Clearing by levels goes round.** Adaptive, pocket clearing, contour,
   ramp and flat take each fixture's forbidden region with the part's at
   each level; 2D pocket and 2D adaptive take it out of their areas. These
   are planned round it, not trimmed after: a clearing pass cut out after
   planning would leave material the next pass meets at full width. Every
   tool stops with its edge on the same line, the fixture's outline grown by
   its clearance, so a finish never digs past where the roughing stopped.
3. **Everything else is cut out, in one place.** Where a laid path's feed
   comes within a clearance (profile, the drop finishes, 3D spiral, grain
   finish, facing, trace, engrave, chamfer, bore, thread, slot), that
   stretch is cut out (`held::cut_out`, `path/held.rs`), beside where avoided
   faces are already cut out, and the linker joins the pieces by lifting
   over. Drilling skips a hole it cannot reach.
4. **The check, CC117, fails.** On every posted move, rapids and the first
   and last moves included, the cutter, shank, holder and nose must keep
   each fixture's clearance, less the tolerance; exact along straight moves,
   as CC112 is. It is the net under the other three, and holds every
   strategy, present and future.

And what was left is said: a note, CC249, for each operation, naming the
fixture, the length of passes left out and the holes skipped; the material
left stands in the simulation and in CC206 as any other.

### The app

A *Fixtures* list on the setup's Parts tab (since 2026-12-11 a *Fixtures*
tab of its own, between Models and Position, and a Fixtures group under the
setup in the tree: [decision 0094](0094-tree-groups-and-drag-and-drop.md)),
each a card: its shape, size,
where (each axis against the stock or at a work coordinate, or picked on the
stock in the view, as the work zero is), how high above the stock, and its
clearance; added as a box, a cylinder or from a model of the job. Fixtures
are drawn solid in their own colour with their clearance as an outline, in
the setup and in playback, under a *fixtures* box in the view's SHOW list. A
changed fixture makes the setup out of date, and its edits are named in the
history.

## Chosen unless the owner says otherwise

1. **A clearance of 5 mm** when the file does not say, sideways and above: a
   clamp is never placed to the millimetre.
2. **A fixture in the way fails the program** (CC117) rather than warning.
3. **Lifts rise over a fixture** even above the job's clearance height.
   Nothing knows the machine's Z travel yet, so a very tall fixture is the
   user's to judge; the documentation says so.
4. **A box or cylinder is a column** from its top to the table: an
   overhanging clamp arm is entered as its footprint. A model fixture keeps
   its true upper shape.
5. **Formulas** in a fixture's numbers come later, with the other setup
   settings' machinery.

## Not in this plan

- Ignoring a fixture for one operation (decided against, above).
- Fixtures on the machine or table, shared by every job (TODO item 13, a
  machine).
- Strategies other than adaptive and pocket clearing reading a carried
  stock, so the second setup of "cut, move the clamps, cut the rest" re-cuts
  some air with profiles and finishes.

## Stages

Each on its own branch, with module tests while working, and the full gates
and both systems' held programs once at the end of each group. Until a job
has a fixture no program moves.

0. **This record**, and core's shared test scaffolding renamed from
   `fixture` to `testing`, so that a fixture in the code is one on the
   table. Built.
1. **The fixture itself.** Built; see below.
2. **The check, CC117.** Built; see below. A job with a clamp in the way
   fails CC117 and is not posted: an honest check until stages 3 to 5 plan
   round it.
3. **Moves between cuts.** Built; see below. The `Clearance` wrapper; the
   first move down, a tool change and the last move home. CC243 ("lifts that could have stayed
   down") does not count a lift a fixture forced.
4. **Clearing goes round.** Built; see below. Adaptive, pocket clearing,
   contour, ramp, flat, 2D pocket and 2D adaptive; judged by pictures and by
   the load beside the island left round a clamp.
5. **Everything else is cut out, and what was left is said.** Built; see
   below. The one trim for the remaining strategies; drilling skips; CC249;
   a held job (`fixtures/jobs/clamped.camcraft`) with a box clamp, a screw
   and a model fixture, its programs held on Windows and Linux.
6. **The app.** The panel, the pick, the drawing, the SHOW box, staleness,
   the history, help and `docs/app.md`. Built; see below.

### Stage 1, as built

- `crates/camcraft-core/src/job/fixture.rs`: `FixtureDef` (its `name`, its
  `shape` flattened into the table as a stock's kind is, its `clearance`,
  written only where it is not 5 mm), `FixtureShape` (`box`, `cylinder`,
  `model`, by `shape`) and `FixturePlace` (by `from`); on `Setup` as
  `fixtures`, the `[[setup.fixture]]` tables, written only where there are
  some. A box's `angle` is written only where it is not 0. `size`, `x`, `y`
  and `top` have no default: a box says where it stands and how high.
- Checked with the setup (`Job::check_fixtures`, from `check_setup_where`):
  a name, once in the setup; a box's size and a cylinder's diameter above
  zero; an angle, places and a top that are numbers; a top not measured from
  the selection; a clearance at least zero; a model that is the job's, not
  one of the setup's parts, not built into one of its stocks and not laid
  by a sheet. Each refusal says what to do.
- A model the job removes takes every fixture that is it with it, and the
  caller is told which (`TakenOutOf::fixtures`; the app's log says so); a
  model renamed is renamed in its fixtures; `Job::model_users` names them;
  `Job::models_for` loads a fixture's model with the setup's.
- The record of the format's defaults holds probes of a fixture, its three
  shapes and its four places: a setup without the key is read as before and
  cuts exactly as before. It was `job-defaults/version-2.txt` recorded
  again while this was built; since the job file became format 3 before
  any release had fixtures, format 2's record is as 0.17.0 had it and the
  probes are in `version-3.txt`.
- `setup::prepare` places each fixture in the setup's frame,
  `Prepared::fixtures`, a `PlacedFixture` each: its name, its clearance and
  its mesh. A box is a block from the table to its top, turned about its
  middle; a cylinder the prism round its circle at the job's tolerance; a
  model its mesh taken into the frame as a part's is, each copy where it
  stands. None is merged into the part, its faces, its pieces or its
  bounds, and the part's heights, shadow and stock are as they are without
  them, which a test holds in all 24 ways a part may sit. A fixture's model
  not loaded is the error a part's is.
- The NC program fingerprint takes the setup whole, so its fixtures, and
  every model `models_for` loads, so a fixture's model file: a fixture added,
  moved or its file changed puts the NC programs out of date, and a setup
  with none has the fingerprint it had. In the app, a fixture changed puts
  the setup's run out of date, every operation of it (`SetupInputs`, `Cut`; since decision 0086, the stage keys).
- A job whose fixtures stand clear of every move runs, passes its checks
  and posts the cuts and the moves across that the same job posts without
  them; only before its first cut and after its last is a rapid straight up
  or down raised, or one added, to the height every fixture's top and
  clearance asks. The same job with a clamp where a pass goes fails CC117
  and is not posted (`run::tests`). Built with stage 1, when nothing a run
  made read a fixture, the test held the programs byte for byte; since
  stages 2 and 3 it holds this.

### Stage 2, as built

- `crates/camcraft-core/src/fixtures.rs`: `Fixtures::of(&prepared.fixtures)`,
  each fixture's mesh indexed once, empty where there are none. Asked of a
  tool, `Fixtures::held(cutter, body, short, slack)` holds the cutter and the
  rest of the tool (`Assembly::body(0, 0)`) over every fixture, grown by its
  clearance less `short`: the check takes off its slack, what plans moves
  will take off nothing. `Held` answers how far a point is inside a
  clearance (`inside_at`), how far a move goes inside one at worst, which
  and where (`along`, `keeps_out`, `clear`), and the lowest a level move
  across from one place to another keeps out of every one (`across`);
  `Fixtures::above_all` is every fixture's top and clearance, the lowest a
  program may come from or go to anywhere at.
- **One tool grown, asked exactly.** The tool keeps a clearance `c` from a
  fixture exactly where the tool grown by a ball of `c` does not meet it.
  That grown tool is held as convex pieces, each a tool the drop-cutter
  drops exactly, and each asked along a move as CC112 asks the cutter
  (`KeepOut::of_pieces`): exactly along a straight move, the bound on a
  concave function holding for each piece and each triangle, and an arc as
  chords grown by the share of the slack they stray. A flat, ball or corner
  radius grown is the same family again. A V-bit grown is no V-bit, its tip
  and its rim rounded: it is exactly the union of three pieces, its tip
  grown, a corner-radius tool `c` round and `c` below it; its flank moved
  `c` out, a V-bit of the same angle with a flat tip where the flank meets
  the rounded tip, `c·sin α` below it; and its rim grown, a corner-radius
  tool whose corner's middle is the rim. The rest of the tool is
  flat-ended cylinders, a taper as steps no wider than the slack more than
  it (`Body::cylinders`): a cylinder is a flat end mill set higher, and
  grown it is a corner-radius tool, so the same bound serves. Each piece,
  as the drop-cutter holds every tool, stands as a column of its widest
  radius above itself, which only keeps the tool further off.
- What was learnt: the three pieces of a grown V-bit were held to an answer
  worked out apart from the tool's profile alone, the lowest any ball of
  the clearance round a point of it reaches at each distance from the axis,
  against columns, a box, a turned box and a screw's prism, whose nearest
  point to the axis is on the top's edge: on random moves, with a flat, a
  ball and two V-bits each on a shank in a holder, in to within 1e-5 mm
  wherever either says in, and clear wherever the other says clear.
- **CC117** (`session/fixtures.rs`, `kept`, run only where the setup has fixtures)
  asks every move of every operation's program, from where the one before
  it ended, with the tool held as the operation's assembly was (its
  machine's nose where it had one, and the lengths it assumed), grown by
  each clearance less the tolerance and the smoothing tolerance; and holds
  the first move and the last no lower than `above_all`, less the same,
  since the machine goes across to the first and from the last at their
  height. It names the fixture, the first move in, where, how far inside,
  and the deepest. It reads nothing of how the moves were made.

### Stage 3, as built

- **One more `Clearance`**, `ClearOfFixtures`
  (`crates/camcraft-core/src/fixtures.rs`), wrapped round the operation's
  others in `run/operation.rs`. It holds the tool over the fixtures grown by
  all of each clearance, its arcs to the job's tolerance. `safe_z` is the
  inner height or the lowest a level move across keeps out of every
  clearance (`Held::across`), whichever is higher, so a crossing goes over a
  clamp taller than the clearance height. `keeps_clear`, which every link
  that stays down is asked, refuses one whose straight pieces come within a
  clearance. A new question, `Clearance::keeps_off(from, moves)`, true
  unless a clearance knows of something, asks the moves as they are, arcs
  and all: of the way a link that stays down chose, a lead on and off, a
  helix's lowest turn and a ramp, each before it is made. A fixture is met
  from above, so a helix whose lowest turn is clear is clear all the way
  down, straight up from a clear place stays clear, and straight down ends
  at a place the cut asks for. `keeps_off` was added rather than asking
  `keeps_clear` of leads, since the shank's own clearance from the material
  answers `keeps_clear` too, and asking it of leads would move programs
  without fixtures. `apart` is the inner one's.
- **The program's ends.** The height an operation's program comes to its
  first cut from, leaves its last at, and its tool changes cross at, is its
  clearance height, raised where the setup has fixtures to
  `Fixtures::above_all`, every fixture's top and clearance, if that is
  higher. The raised height is the one `link_params` takes as its `start_z`
  and `end_z` and the one stored as `OperationResult::clearance_z`, which
  the post's drilling cycles cross at; the clearance field's fallback, where
  the material is unknown, is still the operation's own. So the post
  changes nothing: between two operations of one program it crosses at the
  first's last height or the next's first, both raised. Nothing knows the
  machine's Z travel yet.
- **Which machine the links see.** The tool the links plan round is
  `Assembly::of(spec, Work::machine())`: the spindle's nose only where the
  machine may change the operation's moves (decision 0070), so the paths
  stay the same on any machine and a run for another machine may still take
  them. CC117 checks with the machine the tool is held on. Where a tool with
  no holder of its own is held in a nose wider than its shank, and the
  operation does not keep the rest of the tool clear, a link beside a tall
  fixture can be planned clear and still fail CC117: honest, but a choice
  the owner may make otherwise, by letting fixtures make the machine reach
  a setup's paths.
- **CC243** does not count a lift whose straight line across comes within a
  fixture's clearance (`Sense::kept_off`, asked by the session with the tool
  held over all of each clearance, `sense::held_over`). The app's own
  reading of the measures, in the Analyze tab, and the proof's tables ask
  it the same way, so all three count the same lifts.
- **Without fixtures** `ClearOfFixtures` holds nothing and answers as the
  clearance inside it does, the arrival height is the clearance height, and
  every held program is the same byte for byte.

### Stage 4, as built

- **Where the tool may not be, round the fixtures.** `PieceReach`
  (`strategy/reach.rs`) answers, at each level, where the tool's centre may
  not be for a set of meshes each held by a set of pieces, built as the
  part's region is (`LevelReach`): each piece's profile in bands, each band
  the mesh's shadow above it grown by its radius, the bands of every piece
  asked together, highest first. The pieces are the ones CC117 asks
  (`Fixtures::reach`, `fixtures.rs`): the cutter grown by the clearance and
  each cylinder of the rest of the tool grown by it, one function
  (`grown_pieces`) making them for both, so the region and the check cannot
  drift apart. A piece's bands start where its tip sits on the tool. The
  region overstates by what the part's does (half the tolerance and two
  fifths of the arc tolerance), and never understates: a test holds, for a
  box, a box turned 30°, a screw's prism and a model of two stepped jaws,
  with a flat, a ball and two V-bits in a holder and a bare flat, at ten
  levels, that a point outside the region is one CC117's `Held` finds clear
  and a point inside it shrunk by that overstatement is one it finds in. No
  gap was found between the two constructions, and none needed a fudge:
  they are one construction. What is left between them is stage 3's: the
  paths plan round the tool on `Work::machine()`, CC117 checks the machine
  the tool is held on.
- **Kept apart from the part.** `LevelReach::with_fixtures` carries the
  fixtures' `PieceReach` beside the part's own, asked only by
  `fixtures_all`; the part's region, its walls, its flats, the stock left on
  it, rest material, shallow levels and floor detection never see a
  fixture. Each strategy takes the fixtures' region out of the room it
  already had, through `reach::outside`, which leaves the room as it is
  where the two do not meet, so a far fixture moves nothing. Without
  fixtures the region is `None` and no code path changes.
- **Each strategy.** Adaptive takes it out of each level's allowed region
  before blending, so its passes, helices and stay-down ways are planned
  in what is left; pocket clearing out of each level's reachable region,
  its stock left on the part still the part's alone; flat out of the floor
  left to clear; contour and ramp out of where each level's passes may be,
  so the stretches within a clearance are left out and a ramp's wall a
  fixture breaks is cut level by level, as an open pass; 2D adaptive out of
  each level's room. A 2D pocket cuts the same rings at every level, so it
  takes the region at its floor, the largest for a fixture met from above:
  its clearing goes round it, up to its edge, while its finishing passes
  are its own walls', those the region breaks cut as the stretches outside
  it (`WallPass::Stretch`), and its leads are kept out of it. A pocket's
  finishing passes round the island would have been a light cut along a
  fixture's side. Entries and leads are planned in the room the region
  leaves; stage 3's `keeps_off` still refuses any link, lead, helix or ramp
  the linker makes that would come within a clearance.
- **Tests.** Each of the seven runs on the basic operations' block
  (`fixtures/step/ops_block.step`) with four fixtures: a clamp over the
  stock's -X edge reaching 7 mm into the pocket, a screw standing 3 mm off
  the pocket's floor, a tall clamp over the +Y edge beside the round pocket
  that only the holder (40 mm across, 20 mm over the tip) would meet, and a
  model vise of two stepped jaws on the ±Y sides
  (`session/fixtures_round.rs`). Each passes its checks, CC117 among them,
  and gouges nothing; a clearing leaves more than without the fixtures only
  within their reach, the footprint grown by the clearance and the cutter,
  or the holder where the levels are low enough for it to meet the
  fixture; a finish cuts only along passes it cuts without them, and less.
- **What the pictures showed.** On the block, adaptive goes round the clamp
  and the screw in the pocket in arcs fanned from the walls in, each under
  its limit (most beside a fixture 1.848 rad against 1.911); at the round
  pocket's floor its spiral stops in a straight edge 23 mm from the tall
  clamp, where the holder would come within its clearance. Pocket clearing's
  rings wrap the clamp's island and close round the screw's. The holder is
  what keeps the tool furthest off: at the lowest levels the clamp over the
  -X edge, 30 mm high, keeps the tool's centre 23 mm off, not 6, and the
  stock's -X margin beside it is left. The figures, the same job without
  the fixtures first: adaptive fed 6636 mm and 6185, rapids 23 and 83
  (451 mm and 2458), lifts 7 and 27, fed through air 47.8 s and 124.1 s,
  passes 51 and 282; pocket clearing fed 3344 mm and 2570, rapids 68 and 96
  (2253 mm and 2738), lifts 22 and 31, through air 158.2 s and 169.1 s. The
  fixtures split the waste round the part into pieces, each entered and
  left at each level, and turn adaptive's spiral in the pocket into fans,
  each fed back to its start through what it cleared: more air, as any
  island makes. Measured by `fixtures_round::measure`, by hand.
- **Not done.** A fixture's region is held as bands no more than 4096 to a
  piece (`MAX_BANDS`): a large clearance at a fine tolerance could reach it,
  and the run then fails with the profile's error rather than planning.

### Stage 5, as built

- **One trim, beside the faces avoided.** `clear_of_fixtures`
  (`path/held.rs`) cuts out of a path every stretch where the tool would
  come within a fixture's clearance, asked with the same `Held` CC117 asks,
  built with the whole clearance (no tolerance taken off), so a stretch the
  trim keeps is one CC117 passes. A move `Held::keeps_out` shows clear is
  kept whole; any other is walked at half the cutter's radius and each step
  that is neither in at both ends nor shown clear is halved to the job's
  tolerance, so a stretch kept is shown clear and a stretch cut out is no
  more than a tolerance longer than it has to be. It shares the pieces'
  bookkeeping with the trim for faces avoided and the holder (`cut_out`,
  now over stretches, `cut_out_by`), whose programs do not move: each piece
  left is open, starts with a link the linker plans, and the ring a fixture
  cuts once is one piece. It runs in `run/operation.rs` after the strategy
  and the faces avoided, before the linker; the strategy's
  `Uses::fixtures` says which operations (`KeepsClear`, beside the other
  facts of each strategy since 2026-12-07). A path no fixture reaches is
  given back as it was.
- **The pieces of a pass go on beside a fixture.** Kept in the pass's
  order, the pieces a fixture cuts a facing's back-and-forth rows into
  alternate sides of it: each ends at the fixture, and the next starts on
  its other side, so every piece was a lift over it and an entry into
  material again. On the clamped job that was 12 entries where the facing
  without fixtures makes one, each the facing's own ramp, 2° down from the
  safe distance above the stock to the level 2 mm under its top: 114.6 mm
  at the ramp feed, half of it in the air. That was all the facing's extra
  feed (11 ramps more, 1260 mm, less the 248 mm left out, and 2 mm fed up
  at each lift) and nearly all its extra air (11 × 57.3 mm at 900 mm/min,
  42 s). So now, within one pass, where a later piece starts within the
  tool's width of where the last ended, at its height, with the straight
  between them clear of every fixture, it goes next
  (`Out::go_on_beside`); else the next in order does. The rows on one side
  of the clamp are cut one after another, linked at the level along its
  clearance, then those on its other side. A piece is never taken into
  another pass, so the passes keep the strategy's order and no level comes
  before the one above it. Only the fixtures' trim does this; the trims
  for faces avoided and the holder are as they were.
- **Which strategy gets which, and why.**
  - *Cut out* (the trim): profile, facing, trace, a chamfer along an open
    edge or round a boss, and the parallel, scallop, pencil, 3D spiral,
    spiral, radial, morphed spiral, project and morph finishes and grain
    finish. A fixture is met from above, so the deeper a level the more of
    it is cut out: a profile's lower levels stop at least as far from a
    clamp as its upper, and each level is still the slot a profile always
    is, entered by a plunge where a piece starts (a profile's spiral ramp
    is its own and is not made for a piece). A finish's passes stop where
    the cutter would come within the clearance; its next pass, a stepover
    over, stops on the same outline grown by the clearance, so no pass meets
    more than its stepover beside a fixture. Facing is the one where a
    later pass meets more (below).
  - *Each feature whole or not at all*: drilling, bore, circular, thread,
    slot, engraving, and a chamfer round a hole. Half a hole, half a thread
    or half a letter is of no use, and a bore cut short would leave a wall
    the next pass round must take all at once. Each hole, round, slot,
    shape or chamfer is planned alone (`reached_features`) and dropped if
    any move of it comes within a clearance; the rest are cut as before. A
    drilling cycle crosses between holes at the operation's clearance
    height, which stage 3 already raises over every fixture, so a hole's own
    moves are all that need asking.
  - *Gone round* (stage 4's seven): left as they were. A strategy's room is
    now asked which fixtures' own regions took something out of it
    (`FixturesAt`, `PieceReach::logging_to`), for CC249.
- **CC249**, a note, never a failure (`session/fixtures.rs`, `left`): for
  each operation a fixture changed, which fixtures; for each, that the
  operation went round it, how many millimetres of its passes were left out
  within its clearance, and each hole or feature not cut with where it is.
  An operation no fixture changed says nothing. What was left stands in the
  simulation and in CC206.
- **The held job**, `fixtures/jobs/clamped.camcraft`: the basic operations'
  block in stock 10 mm bigger each way, a strap clamp over the stock's front
  edge reaching 11 mm onto the part and over the hole at X35, a screw
  standing 2 mm proud through the waste at the back right corner, and a
  vise's two jaws on the left and right sides, a model made by camcraft's
  own code (`fixtures/stl/vise-jaws.stl`, held by
  `fixtures_clamped::the_vise_fixture_is_these_jaws`). Faced, roughed with
  adaptive clearing, profiled, finished with a parallel and drilled; the
  hole under the clamp is not drilled. Its programs are held on Windows and
  Linux.
- **`camcraft picture` draws fixtures** (`--show fixtures`, shown unless
  `--show` says otherwise where the setup has some): each solid, depth
  tested as the part is, in the app's violet, its clearance a line at its
  top, hidden as the stock's box is. The outline is
  `PlacedFixture::clearance_outlines` in core, which the app's view now
  draws too, so there is one definition; it is one outline for each
  separate piece of the mesh, so a vise's two jaws are two outlines rather
  than one round the whole stock between them. The colour is a constant of
  the picture's own beside the app's `theme::FIXTURE`: the app is a binary,
  and the command line does not depend on it.
- **What the pictures showed**, each operation alone on the clamped job,
  from above. Facing's rows stop on the clamp's clearance either side and
  start again past it; the rows left of the clamp are linked to each other
  along its clearance, then the tool lifts over it to those right of it,
  and over its corner to the rows past it; round the screw, at the back
  right corner where the rows turn, it lifts four times, once for each
  turn the screw breaks.
  Adaptive clearing goes round the clamp and the screw, as stage 4 does,
  and clears the stock right of the clamp through links that cross over it
  at each level. The profile cuts all round but the clamp's bridge and the
  part's back right corner beside the screw, its lowest two levels stopping
  further off the clamp than its upper ones, where the holder would come
  within the clearance. The parallel finish's rows stop round the clamp's
  clearance, round at its corners. The drilling drills one hole of two.
- **The figures**, each operation alone, without the fixtures and then with
  them (`fixtures_clamped::measure`, by hand). Facing: fed 3141 and 3603 mm,
  rapids 3 and 22 (10 and 483 mm), lifts 0 and 6, through air 8.9 and
  32.4 s; before the pieces went on beside the clamp, 4142 mm, 36 rapids
  (835 mm), 11 lifts and 52.0 s. What is left of the difference is the six
  lifts and their six ramps back into material, each 114.6 mm and 3.8 s of
  it in the air. Its passes, 24 and 12, count different things: the
  strategy's rows without the fixtures, the trim's pieces with them. Roughing: fed 9161 and 9205 mm, rapids 19 and 81, lifts 7 and 27,
  through air 175.2 and 183.2 s, most arc beside a fixture 1.468 rad, none
  full width. Profile: fed 1487 and 1385 mm, lifts 0 and 8, through air 4.3
  and 19.1 s, 270 mm of passes left out. Finish: fed 4398 and 4148 mm,
  lifts 1 and 6, 271 mm left out. Drilling: two holes and one. CC117 passes
  every operation; CC206 says 126.8 mm² left over the part without the
  fixtures and 419.9 with them, the difference the clamp's footprint on the
  part and the undrilled hole under it.
- **Facing meets full width past a fixture.** The first row past the clamp,
  in the order facing sweeps, cuts full width where the rows before it were
  cut short, 1.9 mm deep, over the clamp's width and its clearance and the
  tool either side (about 28 mm of a 122 mm row); no other operation cut
  full width that it did not without the fixtures. CC239 did not note it,
  and that is its rule working as meant, not a gap: CC239 notes a
  full-width cut deeper than half the bit's diameter (`SLOT_DEPTH`, 3 mm
  for this 6 mm bit), where chips have no way out but up, and 1.9 mm is
  not. The note is unchanged. Sweeping towards a fixture rather than
  past it would avoid it on the side it approaches, and leaving the strip
  behind a fixture uncut would avoid it everywhere, at the cost of material
  left; neither is built, and the owner may choose.
- **Not done.** Every entry into material, beside a fixture or not, ramps
  from the safe distance above the material, so half of a 2 mm facing's
  ramp is fed through the air; and the facing's first row, whose tool only
  touches the stock's edge where it starts, is ramped into along 114.6 mm
  with or without fixtures. Both are the linker's, for every operation, and
  move every held program that ramps; neither is changed here. A model
  fixture's clearance outline is the convex hull of
  each of its pieces, not its true outline. Nothing knows how high the
  machine can lift.

### Stage 6, as built

- The panel (`crates/camcraft-gui/src/properties/fixtures.rs`), on the
  setup's Parts tab under its models, stock and *Starts from*: a card each,
  titled by its shape, with its name, a box's size and angle, a cylinder's
  diameter or a model fixture's model, where a box or a cylinder stands
  along X and Y in the words a fixed stock's place uses, its top as an
  operation's heights are given but never from the selection, and its
  clearance. Only the angle, the top and the clearance are marked when
  changed: the rest have no default in the job file either. The models a
  fixture may be are those `Job::check_fixtures` takes, asked of a copy of
  the job with each model the setup's only fixture, so the app keeps no rule
  of its own.
- A new box is 50 by 25 mm, a cylinder 25 mm across, each 25 mm above the
  stock's top, with the default 5 mm clearance: the strap and bolt of a
  hold-down clamp, and the knob of one. It stands with its middle on the
  stock's left side halfway along it (`x` from the low side by 0, `y` at the
  middle), so half of it is over the stock and it is seen at once, and the
  person moves it from there. A copy goes after its original and, where it
  stands from one side of the stock, stands as far from the other: clamps
  come in pairs. Both are `document/fixtures.rs`.
- **Pick on the stock** arms a pick (`Slot::PlaceFixture`) that takes any
  point where the ray meets the box round the setup's stock, or the table,
  the plane of its bottom, beside it no further out than the box's longer
  side (`Accept::Place`, `Target::OnStock`); the fixture's outline is drawn
  standing there under the pointer. The point is kept against that box,
  from the nearer side along each axis (`from = "min"` or `"max"`, its
  offset rounded to 1 mm, or to a sixteenth of an inch in a job in inches),
  or at its middle where within half a step of it; never as a work
  coordinate. So a clamp picked on the stock stays where it is on the stock
  when the work zero moves, as a clamp on the machine does, and the place
  reads as a person measures it, from the stock's edge with a rule. Nothing
  picks a fixture, and no ray is stopped by one.
- The view draws each fixture solid in `theme::FIXTURE`, a muted violet that
  is neither the part's nor the material's grey nor any move's, pick's or
  plane's colour, in the same first pass as the part, and its clearance as
  closed lines at its top round the convex hull of its mesh seen from above,
  grown by the clearance with rounded corners
  (`view/fixtures.rs`, `OutlineKind::Fixture`). A model fixture's hull may
  take in a hollow its true shape leaves open; it is a drawing, and what
  keeps moves clear goes by the mesh. The fixture whose card is under the
  pointer, or holds the field being edited, is drawn again in the hover
  colour; while another slot is armed the fixtures are not drawn, and while
  one is being placed they are. A *fixtures* box in the Show panel, there
  only for a setup with some, hides them and their clearances in the setup
  and in playback.
- Adding, editing, duplicating and removing a fixture each remake the
  setup, as stage 1 made any change to one do, and each is one step to
  undo, named with the fixture and the setup ("add fixture clamp to setup
  top", "clearance of fixture clamp of setup top"). A model renamed says in
  the log which fixtures are it, as one removed already said which went.
