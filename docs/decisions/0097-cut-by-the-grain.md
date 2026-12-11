# 0097 — Cut by the grain: how every cutting move meets it

**Status:** decided, 2026-12-10, from the owner's approval of the plan that
day; stages 0 and 1 built. No program moves from them. · **Milestone:**
unreleased

## Question

The owner gets tear-out at a part's corners and elsewhere on its walls, and
small chips in places on a bowl finished with a ball by a scallop or a 3D
spiral, which he takes to be where the surface runs across the grain. He
asked for an option on the finishing operations that respects the wood's
grain, and whether it could apply to every operation.

[Decision 0061](0061-what-the-stock-is-made-of.md) already notes walls cut
against the grain (CC240), and left sloped surfaces out (its case b): it
found that the spindle's turn, not the travel, decides which way the edge
crosses the fibres where a ball or a flat makes a surface, and that no study
gives a rule for travel over a slope, so a rule would be a guess. Before any
path is changed by the grain, the program needs one measure, for every
cutting move, of whether it makes its surface with the grain or against it,
which can be looked at in a picture and counted.

## What was known

- The edge makes the surface where the tool touches it, and there it moves
  round the tool's axis, level: along the surface's contour line, square to
  the way the surface falls. Which way along it is set by the spindle's turn
  and by which side of the axis the surface is, not by the travel.
- Where the fibres ahead of the edge run out of the part, the edge lays
  them down behind it: with the grain. Where they run into the part, the
  edge gets under them and lifts them: against. On an upright wall this is
  0061's rule: with a clockwise spindle, a wall turned clockwise from the
  grain, seen from above, by less than a right angle is against it. Round a
  disc or a bowl it gives tear-out in two opposite quarters, the old
  woodworker's observation, inside and outside alike.
- The travel decides only how the edge meets the surface: conventional, it
  leaves the surface, lifting what it is under; climbing, it comes to the
  surface and presses the fibres on. The studies behind 0061 find the torn
  fibres in the first.
- On a slope the fibres, which lie level in the stock, dive into or rise out
  of the surface less steeply as it flattens; on level ground they lie in
  it, and the edge only shears along them. So the same reasoning holds on a
  slope, weaker as it flattens; it does not need a study of travel over a
  slope, since the travel does not decide it.

## Decision

### The measure

`camcraft_core::load::lean(grain, normal, spindle)`, where `normal` points
from the part into the air and `grain` is the level unit vector of the
stock's grain there.

- **The edge's way** where it makes that surface, `s`: level, along the
  contour, `Z × n` with `n` the normal's level part, made a unit vector;
  reversed for a counter-clockwise spindle (`edge_way`). Level ground has
  none and is neither with nor against.
- **The lean**, `m = (g·s)(g·n)`: how far the fibres run along the edge's
  way times how far they dive into the surface. `m < 0`, the fibres rising
  out of the surface ahead of the edge, is against; `m > 0` with. On a
  slope `φ` whose fall is turned `θ` from the grain it is
  `−½ sin φ sin 2θ`: nothing on level ground, nothing where the slope falls
  along the grain or square to it, most at 45°.
- **Three bands.** Against or with only where the fibres dive into the
  surface or rise from it at 20° or more, `asin |g·n| ≥ 20°`, and run within
  80° of the edge's way, `acos |g·s| ≤ 80°`; neither otherwise. On an upright
  wall both angles are the wall line's turn from the grain, so the bands are
  CC240's 20° to 80° exactly; on a slope the first says that ground under
  20° is neither, whatever its turn, as the fibres lie too nearly in it for
  its grain's wander to be told from its line. Both bounds stay judgements,
  as 0061's were.
- **A strength from 0 to 1**, `2|m|`: on a wall the sine of twice its turn
  from the grain, most at 45°. The oak study behind 0061 found the surface
  roughest from 30° to 80° and the deepest grooves at 60°, so whatever is
  worked out from the strength later, as a slower feed, is to be weighed
  against that, not taken as it is.
- **The travel** (`Travel::of`): conventional where the tool goes within 60°
  of the edge's way, `s·d > ½`, climbing within 60° of the other way, and
  **across** otherwise: a pass up or down a slope, or a plunge, where the
  edge neither leaves nor comes to the surface along the travel. The plan
  said conventional or climbing; a scallop's or a parallel's passes run
  across slopes for long stretches, and calling those either would be
  wrong.

A test holds `lean` to 0061's wall rule at every wall angle in steps of
0.05°, for four grains, both spindles and both sides of a wall: they agree in
sign everywhere and in band everywhere away from the bounds. CC240 now uses
`lean` on the wall's normal in place of its own rule, and says and fires
exactly as before.

### Where the surface's normal comes from

The cheapest correct source, nothing re-derived from the model: what the run
already reads.

- **A wall at the tool's side**: the run's reading of which side of the tool
  a wall stands on (0061's `Met::walls`), kept only where the wall still
  stands after the operation, as CC240 has it. Its normal is level, away
  from the tool.
- **Otherwise the ground under the tool**, read from the stock as the
  operation leaves it (the run's keyframe after it): where the tool's
  surface comes nearest what is left, found under it every so many cells,
  then cell by cell; it must come within half a cell of it, or the
  operation keeps no surface there and the stretch is neither. The normal
  is that of the plane fitted through the cells it touches there, those
  within a tenth of a cell of the nearest joined to it, which is the band
  across its way it took: between a finish's cusps, or the whole groove of a
  pass alone, whose chord is level with the surface it is cut in. Where
  they lie too nearly along a line to fit one, the tool's own normal over
  them, turned to point out of the part, and at a flat end's rim, a crease,
  the slope of what is left there. (Averaging the tool's own normals over
  the band was tried first: on a lone groove up a 45° slope it read the
  slope 7.5° too steep, since the band's cells lean the groove's way round
  its middle.)
- **A sample meeting more than one surface** says the worse: against before
  with before neither, conventional before across before climbing, then the
  stronger.

`GrainReading::of` reads a path so, sample by sample along each move in
material as the run's engagement samples it, and comes to `GrainFigures`:
how far the operation goes in material, how far with, neither and against,
and of against, how far conventional, climbing and across.

### Where it is seen

Nothing reads the measure to lay or change a path; no program moves.

- **The JSON report**: `load.grain` for each finishing operation (one whose
  strategy does not clear: a roughing's walls are cut again) on a stock that
  gives a grain level in the setup, in millimetres
  ([command line](../command-line.md)).
- **`camcraft picture --color-by grain`**: the path from above or at an
  angle, coloured by sample: with in blue, neither in grey, against in
  vermilion, wide where conventional; a grain arrow, and a legend with each
  operation's figures. Blue, grey and vermilion are told apart by every
  common kind of colour blindness.
- **The app**: the toolpaths' *colour by* offers *grain* where the setup's
  stock gives one level in it, never for a metal; each finishing move is
  coloured by how most of it meets the grain, a roughing's moves are *not
  read*. The Analyze tab's figures say, for each finishing operation, how
  far it cuts against the grain, conventional and climbing, and how far
  with. A note: nothing here ever fails a job.

### What follows (later stages, not built)

A per-operation switch, **Use grain direction**, off unless switched on, so
no held program moves. With it on:

- slower through against stretches, by strength, as a transform over the
  passes like corner slowing;
- no conventional pass through an against stretch for operations that cut
  both ways;
- at a wall's outside corners the end grain first and the long sides after;
  closed passes starting on long grain; the last pass eased through against
  stretches;
- a hole's last pass eased through its against quarters, and a note where
  roughing cuts conventional against the grain.

What the measure offers them: the band, travel and strength of each sample
along a move, and where on the move it is (`GrainReading::samples`).

## Result

Stage 0 tried the measure on plain shapes, in maple with a clockwise
spindle: a disc and a square block finished by contour and 2D profile, a
round bowl hollow and an oval one in a block finished by scallop, and the
repository's made-up dish by 3D spiral and scallop; grain along X, along Y
and at 30°; each seen from above, coloured by it.

- **The two opposite quarters, every time**, as predicted: grain along X,
  against between +X and +Y and between −X and −Y, outside the disc, inside
  the bowl and the oval, and on both of the dish's walls alike; turned with
  the grain. Round the disc a third of the length is against, from 10° to
  70° round it: CC240's band.
- **A square block with its sides along the grain or across it reads
  nothing on them**: they are neither. The tear-out at its corners is the
  edge breaking out of end grain as it leaves, which this measure does not
  see; stage 4 is for it. Turned 30°, its long sides are against all along.
- **Scallop in a hollow cuts every surface it makes against the grain
  conventional**, asked to climb or both ways: 1 475 mm of 1 476 against
  in the bowl, all of it in the oval. Its rings there run clockwise seen
  from above, as its posted program shows. Its *climb* puts the side still
  to finish on the tool's right, which from the rim down is the inside of
  the hollow, below the tool. But a ball makes the surface up the slope from
  its tip, and there the edge leaves the surface into the material. The
  path-sense reading of 0058, which reads the side the material stands on,
  calls the same passes climbing. On a dish's outside, a boss, scallop
  climbs most of it.
- **The 3D spiral climbs a hollow's wall and cuts a boss's conventional**:
  it turns one way all over, and the same turn meets the two walls from
  opposite sides.
- An oval hollow has least against with its length along the grain: 12% of
  scallop's length, against 20% across it and 25% at 30°.

So a finish's direction, as each operation means it today, does not say how
the surface it makes is cut. Stage 3 is to choose each pass's direction by
this measure where the surface is against the grain.

## What is not done

- **Grain that wanders.** The measure takes the grain the user gives as a
  straight line through the stock; a board's runs round knots and out of
  its face. It is a flag, not a prediction, as 0061's was.
- **Grain that is not level** in the setup: a setup looking at the stock's
  side is not read, as CC240's is not.
- **An arc is coloured whole** in the app, by most of its samples; the
  command line's picture colours it sample by sample.
