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
- **A strength from 0 to 1** (`strength`). Stage 1 had `2|m|`, on a wall
  the sine of twice its turn from the grain, most at 45°; but the oak study
  behind 0061 found the surface roughest from 30° to 80° and the deepest
  grooves at 60°, and stage 2 slows by the strength, so it is now that:
  the angle `β` the fibres make with the surface in the plane the edge
  cuts in, `atan2(|g·n|, |g·s|)`, read on a roughness through 0 at 20°, ½
  at 30°, 1 at 60°, ½ at 80° and 0 at 90°, straight between, times how
  much of the grain lies in that plane, `hypot(g·s, g·n)`. On a wall `β`
  is its turn from the grain and the second is 1; on a slope the second
  shrinks as the grain runs out of the plane. Nothing in stage 1 read the
  strength: its figures, colours and CC240 are as they were.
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

### Stage 2: slower against the grain

A switch on each operation, **Use grain direction** (`passes.use_grain`),
off unless switched on, so no program moves with it off. Every strategy
that finishes a surface has it (`StrategySpec::uses().grain`); the
clearings, adaptive, facing, drilling, threads, slots and engraving do not,
as they leave no surface the grain can tear or their walls are cut again.
In the app it is offered only where the setup's stock gives a grain and is
not a metal. On, where the stock gives no grain level in the setup, it
changes nothing, and **CC255**, a warning, says so and why.

**Where.** In the run, after the operation's passes are made, trimmed and
ordered, and before they are linked: the passes are cut once more in a copy
of the stock the operation starts from, as the run's own cut does, to read
what the tool meets and the surface it leaves, and `GrainReading::of` reads
them on that. The stock a strategy plans on is not always the material the
operation cuts, so it is not read. Each run of passes between two links
still to be planned is cut on its own, as the linker cuts what it links: the
first try cut the whole path at once, and the simulator cut each such link
as a rapid, a straight line from one pass's end to the next pass's start,
through material the next pass was to cut. That pass's first moves then cut
nothing, and a move that cuts nothing reads nothing: on the trial bowl a
quarter of the length against the grain went unread. The links come after,
so a lead or a link is never eased; a transition, a strategy's own move
along the surface from one pass to the next at the cutting feed, is, as it
makes the surface it goes over. The reading is the operation's own, as it is, with
its travel; nothing here depends on how scallop's direction or the path
sense come to be.

**How much slower** (`path::grain::ease`). Each sample of a cutting move,
against the grain, weighs `w = strength × travel`, the travel 1 cut
conventional, ⅔ across (up or down a slope) and ⅓ climbing. It asks for
`feed × (1 − w (1 − worst))`, `worst` the user's *Feed against the grain*
(`passes.against_grain_feed`, a percentage, 50): the feed on a stretch as
much against as any, a wall at 60° to the grain cut conventional. With the
grain or neither, nothing. A move already slower, at a corner slowed or a
ramp's feed, keeps the lower: easing only ever lowers a feed.

- **Steps.** A feed asked goes down to a twentieth of the cutting feed, so
  that a move is not cut at every sample for a feed a few mm/min other.
- **The floor.** Below a chip about as thin as an edge is round, the tooth
  rubs, burnishes and tears what it was to cut. Where the tool says its
  flutes and the operation its speed, a stretch is never fed so slow that
  the largest chip on it, the feed a tooth times the lead the run reads,
  comes under `THINNEST`, 0.03 mm, the least of the chip window
  (decision 0054), rounded up to a step. Where either is not given, the
  share alone sets the feed: the report says the floor was not known.
- **Pieces.** A move is cut in two where the feed changes along it, at the
  edges of the samples it was read at, each piece on the same line or the
  same arc turning its share: no point moves. A piece shorter than a tenth
  of the tool is taken into its neighbour, the slower; neighbours at one
  feed are joined.
- **No ramp.** The machine's planner (decision 0053) slows before a slower
  block at its acceleration: from 2000 to 1000 mm/min at 700 mm/s² takes
  0.6 mm. Writing ramps would add blocks for what the machine does.

**The default is reasoned, not measured.** Half the feed halves the chip a
tooth takes, and a thinner chip pulls less on the fibres the edge gets under
before they break; much less would bring a finish's chip, whose largest is
0.03 to 0.06 mm at the trials' settings, to the floor, where slowing more
only rubs. No cut in wood was made to set it. An optional test cut would
refine it: the worst quarter of a disc cut in the user's stock, the feed
asked lowered until it comes out clean.

**Where it is seen.**

- `load.grain.eased` in the JSON report: the length against, eased and held
  by the floor; whether the floor was known; the feeds asked, by the share
  alone and as cut, as a mean over the against length and on the worst
  stretch, and where; the slowest feed and where; and how much longer at
  the feeds asked. The machine's predicted time already has the slower
  feeds in it.
- The run's line for the operation, the Analyze tab's grain row, and
  `camcraft picture --color-by grain`, which draws a white line down the
  middle of each against stretch fed slower and gives the figures in its
  legend.
- CC240 fires as before where walls are cut conventional against the
  grain, eased or not: slower is not cured. Eased, it says how much and the
  slowest feed.

### What follows (later stages, not built)

With the same switch on:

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
the surface it makes is cut.

**Stage 2** was tried on the same parts in maple, grain along X (the block
at 30°), 6 mm tools of two flutes at 18 000 rev/min, the 50% left as it is,
each finish run with the switch off and on, timed on a machine moving at
700 mm/s². Feeds are the mean over the length against the grain: asked, by
the share alone, as cut.

| Finish | Against | Eased | Feeds, mm/min | Slowest | Time on the machine |
|---|---|---|---|---|---|
| disc, contour at 1200 | 533 mm, all climbing | none | 1200, 1036, 1200 | | 75.8 s, the same |
| block at 30°, contour at 1200 | 883 mm, all climbing | none | 1200, 1080, 1200 | | 79.2 s, the same |
| bowl, scallop at 2000 | 1476 mm, conventional | 1314 mm | 2000, 1407, 1724 | 1600 | 794.7 to 802.8 s, +1.0% |
| oval, scallop at 2000 | 1027 mm, conventional | 919 mm | 2000, 1462, 1724 | 1500 | 872.7 to 878.3 s, +0.6% |
| dish, 3D spiral at 2000 | 944 mm, 695 conventional | 427 mm | 2000, 1441, 1908 | 1600 | 153.0 to 154.6 s, +1.0% |

- **It does little at ordinary finishing settings.** The share alone would
  take the feed against the grain down by about 30%; the floor lets it go
  down by 14% on a scallop, 5% on the 3D spiral and not at all on a
  contour, and holds 87% to 100% of the length against the grain faster
  than the share asks. These finishes' largest chip at the feed asked is
  0.032 to 0.049 mm, against a floor of 0.03: a contour's already at it.
  Where the feed asked is higher, or the tool's flutes or the speed are
  not given, it slows more.
- **Where it slows is where it should**: the steep rings near a hollow's
  rim, most at 45° to the grain, less on the gentler rings in, and nothing
  where the passes cut with the grain or neither.
- **Its cost**: cutting the passes once more in a copy of the stock took
  3.6 to 4.3 s of a 21 to 26 s run of the bowl's job; reading them 0.2 s;
  easing 0.006 s (measured with a timing print not kept). Stage 3 is to choose each pass's direction by
this measure where the surface is against the grain.

## What is not done

- **Grain that wanders.** The measure takes the grain the user gives as a
  straight line through the stock; a board's runs round knots and out of
  its face. It is a flag, not a prediction, as 0061's was.
- **Grain that is not level** in the setup: a setup looking at the stock's
  side is not read, as CC240's is not.
- **An arc is coloured whole** in the app, by most of its samples; the
  command line's picture colours it sample by sample.
