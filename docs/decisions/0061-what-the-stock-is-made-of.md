# 0061 — What the stock is made of

**Status:** decided, 2026-11-26 · **Milestone:** 0.14.0

## Question

The chip reading ([decision 0054](0054-the-chip-a-tooth-takes.md)) holds
every bit to one chart, a bit maker's for hardwood, whatever the stock is. A
softwood, a sheet of MDF or a plastic wants other chips, the force a cut
takes follows the wood's density, and the way the grain runs decides where a
wall tears out. What does a stock say of what it is made of, what does the
chip reading take from it, and what can a run honestly say of the grain?

## What was known

### The chips a bit wants in each kind of material

- **One family of charts.** The window of decision 0054 is one bit maker's
  chart for its solid carbide two-flute spiral series in hardwood, cutting a
  diameter deep (another maker publishes the very same figures for its
  two-flute spirals in solid wood). The same maker publishes a sheet for each
  kind of material on the same footing, a row for each series of bits, at
  one diameter deep, with the same rule for deeper cuts. For that series:
  softwood 1/8 in 0.006–0.008 in a tooth, 1/4 in 0.007–0.009, 3/8 in
  0.008–0.010, 1/2 in 0.009–0.011; MDF 0.005–0.007, 0.006–0.008,
  0.007–0.009, 0.008–0.010. Its plywood sheets have no row for that series;
  for its two-flute straight bits they give 0.003–0.005, 0.005–0.007,
  0.006–0.008, 0.007–0.009, the very figures of its spirals in hardwood. Its
  hard-plastics sheet gives its two-flute spirals made for plastics
  0.002–0.004, 0.004–0.006, 0.004–0.006, 0.006–0.008. (Read from the sheets
  themselves, 2026-11-26.)
- **Another family runs higher.** Two other bit makers' charts, for solid
  carbide bits a diameter deep, and a machine maker's, agree among
  themselves and give hardwood 1.6 times the first family's chip at 1/4 in
  and 2.3 times at 1/2 in (the same at 1/8 in). Both families put softwood
  a tenth to two fifths above hardwood; they disagree on MDF (the first a
  little above hardwood and under softwood, the second a third above
  hardwood) and agree on hard plastics to within 0.002 in. Where they give
  both, plywood sits at or a little above hardwood.
- **No chart for soft plastics on the same footing.** None found names HDPE
  or UHMW; the rows for soft plastics are for single-flute bits made for
  plastics, or in the second family, whose figures cannot be set beside the
  first's.

### Density

- The US Forest Products Laboratory's *Wood Handbook* (FPL-GTR-190, 2010;
  a US government work, free to use) gives each common US species' specific
  gravity at 12% moisture, on its weight oven-dry and its volume at 12%
  (chapter 5, Table 5-3a), and its density at a moisture content as
  `1000 · G · (1 + M/100)` kg/m³ (chapter 4, Eq. 4-12). Hard maple, 0.63,
  comes to 706 kg/m³; a woodworkers' database gives it 705.
- **The cutting figure follows density.** In a dynamometer study of
  peripheral milling in five species, 287 to 1080 kg/m³ (Curti et al.,
  *Eur. J. Wood Wood Prod.* 79, 2021, 667–678), the force a unit of edge
  takes for each millimetre of chip, `Ks`, is about 0.02 to 0.06 N/mm² for
  each kg/m³, the low end along the grain with a 30° helix, the high end
  across it with 15°: good to about a factor of 1.5 on a species not fitted.
  The grain's angle to the edge alone moves it 1.3 to 3.7 times, most near
  110°.

### Grain and tear-out

- **How grain meets an edge.** In wood cutting the grain's angle is taken
  between the fibres and the way the edge moves (McKenzie's system, as used
  by Goli, Fioravanti, Marchal and Uzielli, *Eur. J. Wood Prod.* 67, 2009,
  257–263). Cutting **with** the grain, the fibres, followed the way the edge
  moves, rise out of the surface it leaves, and a split ahead of the edge
  runs out into the chip. Cutting **against** it, they run down into the
  work, and the split runs below the surface left: torn grain. A planer's
  "chipped" or "torn grain" is the same defect, made the same way, at knots
  and swirls where the grain turns against the knives.
- **What decides the surface.** Goli et al. 2009 separate the grain's
  orientation where the new surface is formed (its *absolute* orientation)
  from its orientation where the chip is thickest (its *relative*
  orientation, which changes between up- and down-milling by twice the work
  angle). They find the chip and the forces follow the relative orientation
  and the finished surface the absolute one, and they cite their earlier
  work finding no great difference in surface quality between up- and
  down-milling for that reason; but also that the edge that, up-milling,
  *comes out of* the surface tears fibres out, where down-milling it moves
  *towards* the surface and presses them down, and that this weighs more on
  the surface left than up against down milling otherwise does. On their
  Douglas fir, cut at 0.1 mm deep against the grain, defects already ran
  under the surface.
- **How far against.** Oak routed at grain angles in steps (Goli et al. 2002,
  as reported by Lungu, Gurău and Coșereanu, *BioResources* 18(3), 2023,
  5334–5350): the surface stayed good at 10° and 20° against the grain, and
  its roughness rose quickly from 30° to 80° against.
- **Which side tears.** Panels of spruce, pine and beech routed with straight
  bits showed torn fibres on one side only, the side cut up-milling (Sütçü
  2013, as reported by Lungu et al. 2023); maple down-milled had a
  significantly better surface than up-milled (Mitchell and Lamaster 2002,
  the same report). Routing practice says the same: where an edge tears out,
  cut it climbing.
- **3D surfaces.** V-grooves routed in maple and oak at angles to the grain
  from 0° to 90° were roughest and most torn at 60° and best along the grain
  (Lungu et al. 2023): the grain matters on a carved face too, but the study
  measured both flanks of each groove and gives no rule for which way of
  travelling over a slope tears.
- **Grain wanders.** A board's grain is not a straight line: it runs out of
  the face, round knots and in waves, so any rule from a grain direction the
  user gives is rough. The research behind this stage rated a grain-aware
  tear-out flag "low to medium" in reliability for that reason.

### What follows for a 3-axis router

**(a) A wall cut by the side of the tool.** The grain lies level in the
stock; the wall is upright, so the fibres meet it at the angle `α` between
the grain and the wall's line, seen from above. The edge at the wall moves at
the spindle's speed along the wall (6 m/s for a 1/4 in bit at 18 000 rev/min,
against a feed of a tenth of a metre a second), and which way it moves is set
by the spindle's turning and by which side of the tool the wall is, not by
which way the tool travels: at a wall on the tool's left a clockwise edge
moves the way the tool goes, cutting conventional; at a wall on its right, it
moves against it, climbing; and the same wall cut either way has its edge
moving the same way along it. So whether a wall is cut against the grain is
a matter of the wall's line alone: with a clockwise spindle, a wall turned
clockwise from the grain, seen from above, by `0° < α < 90°` is cut against
it, and one turned anticlockwise with it; a counter-clockwise spindle the
other way round. What climb and conventional change is whether the edge
lifts the fibres out of the wall as it leaves it, conventional, or presses
them in as it comes to it, climbing: the first is where the studies find the
torn fibres.

This is the old woodworker's observation of routing round a disc: tear-out
in two opposite quarters, where the grain runs against the edge, and not in
the two between.

**(b) A ball or flat finishing over a surface that slopes along the grain.**
The surface is made where the tool touches it, and there too the edge moves
at the spindle's speed, round the tool's axis: level, along the slope's
contour, square to the way the surface falls. Which way the tool goes, up
the slope or down it, does not change which way the edge runs across the
fibres where the surface is formed; it changes only where on the tool the
thickest chip is, which by Goli et al. moves the forces and the chips, not
the surface. The hand-plane rule of "plane downhill with the grain" is for a
blade that moves the way the plane does; a turning bit's does not. Nothing
found measures tear-out against the way a ball or a flat travels over a
slope, and the one study of carving across the grain (Lungu et al. 2023)
gives no such rule. **So (b) is not built**: a rule for it would be a guess
at the very thing the user wants to know.

## Decision

### A stock's material

A stock says what it is made of by an optional `material`
(`camcraft_core::job::Material`), three things a person picks from lists,
none a measurement:

| Field | What a user picks | What is done with it |
|---|---|---|
| `kind` | softwood, hardwood, plywood, MDF (and particleboard), hard plastic, soft plastic | chooses the chip window |
| `species` or `density` | a species from a short list, or a density typed in, kg/m³ | the density the cutting figure follows, kept for stage 4 |
| `grain` | along X, along Y, or an angle from X towards Y | walls cut against it are noted (CC240) |

The kind alone is enough. Left out, nothing is said, and the chip reading
takes the stock to be hardwood, as it did before, and now says so on the
chips line and in CC238. So a job that says nothing reads and runs exactly as
before, and no path or program depends on any of it: the material is read
by the chip reading, after the paths are made. (Since the grain finish, one
operation's paths follow the grain: see the amendment at the end.) How the
app follows a change of material is under *In the app*, below.

A setup's stocks must all say the same material (`MixedMaterials`): its
chips are read against one. A species must be of the stock's kind; a
species and a density are not both given; a density is 50 to 2000 kg/m³.

### The windows

From the first family, the one decision 0054 took hardwood's from, so the
kinds stand on one footing; the second family's higher figures are noted
here and not used (a user's own window, a later stage, is where a user's
bits are measured):

| Kind | 1/8 in | 1/4 in | 3/8 in | 1/2 in | From |
|---|---|---|---|---|---|
| softwood | 0.15–0.20 | 0.18–0.23 | 0.20–0.25 | 0.23–0.28 | its softwood sheet, the spiral series |
| hardwood | 0.08–0.13 | 0.13–0.18 | 0.15–0.20 | 0.18–0.23 | its hardwood sheet, as in 0054 |
| plywood | 0.08–0.13 | 0.13–0.18 | 0.15–0.20 | 0.18–0.23 | its plywood sheet, its two-flute straight bits |
| MDF | 0.13–0.18 | 0.15–0.20 | 0.18–0.23 | 0.20–0.25 | its MDF sheet, the spiral series |
| hard plastic | 0.05–0.10 | 0.10–0.15 | 0.10–0.15 | 0.15–0.20 | its hard-plastics sheet, its spirals for plastics |
| soft plastic | none | | | | no chart on the same footing |

In millimetres a tooth to the hundredth, the charts' inches turned; between
rows and past the ends as decision 0054 says. Particleboard is taken with
MDF, as the charts of the second family take it. **Soft plastic is offered
without a window**: its chips are read, but not held to anything, and the
chips line says no chart was found (`Unknown::Window`); the slot note
(CC239), which needs no window, is still made.

### Species and density

Seventeen species, twelve hardwoods and five softwoods a hobbyist buys, each
with the handbook's specific gravity at 12%, its density worked out by the
handbook's rule (`Species::density`). A wood not on the list, or a board or
plastic, may have its density typed in. Nothing reads the density yet. **The
cutting figure's home is `camcraft_core::load::cutting`**
(`cutting_figure`, `PER_DENSITY`): `Ks` from 0.02 to 0.06 times the
density, N/mm². Stage 4 (power) reads the stock's density through
`Material::density`, takes `Ks` from there, and needs a density for each
kind for a stock that gives only its kind: none is given here, since none
was found on the footing of the handbook's.

### Tear-out at walls (CC240)

**A note, a flag and not a prediction, made only where the stock gives a
grain direction and only by a run that reads the chips**, every run in the
app ([decision 0056](0056-what-the-tool-did-in-the-app.md)) and the command
line's with `--chips`, since it needs what the chip reading reads: where the side of the tool met material, and on
which side of it.

- **What is read.** The chip reading already reads the side of the tool at
  places round its axis, and already asks of each sample whether material
  stands at the rim's right flank and its left, the places within one place
  of square to the way the tool goes: material it runs beside there counts,
  as a wall it leaves does ([decision 0058](0058-does-the-path-make-sense.md)
  reads the side the material is on from the same test). Each move now also
  keeps on which flanks any of its samples found it (`Met::walls`): there
  the tool leaves a wall. Nothing else changes, and no path or program does.
- **Only a wall the operation keeps.** A clearing pass leaves a wall on its
  side that the next pass takes away; tear-out in it goes with it. So a wall
  counts only where, just outside the tool's rim on that side, the material
  as the operation leaves it still stands above the tool's tip. (Found when
  first run on the rail jig: without it, a fifth of the pocket clearing's
  length was noted, the longest stretch along the first ring of its top
  level, all of it cleared by the rings inside.) Tear-out that runs deeper
  than what a later operation leaves for finishing is not seen.
- **The rule.** A stretch of a move is noted where the tool leaves a wall
  **cut conventional** (on its left with a clockwise spindle, its right with
  a counter-clockwise one), whose line, at that point of the move, is turned
  from the grain the way that cuts against it by **20° to 80°**. Under 20°
  the oak study found the surface still good, and a wall so near the grain
  is cut by the grain's own wander as much as by its given line. Past 80° the
  wall is nearly square across the grain, end grain, and which way it runs
  against the edge is decided by how the grain wanders, not by the line the
  user gave. Both bounds are judgements on the studies above, not measured
  limits.
- **Climbing is not noted**: the edge presses the fibres in, and climbing is
  the remedy routing practice gives for tear-out. The note says how much wall
  against the grain was cut climbing, without noting it.
- **What it says**: the share of the operation's length in material that
  cuts a wall against the grain conventional, and where the longest such
  stretch, over consecutive moves, starts and ends, in the setup's
  coordinates; and that cutting it climbing would press the fibres in rather
  than lift them. It is raised where that longest stretch is at least the
  bit's diameter long: shorter, it is the turn of a corner.
- **Only looking down on the stock's face.** The grain is given in the
  stock's XY. A setup that looks at the stock from its top or its bottom
  (its Z the model's Z or its reverse) has the grain level, turned as the
  setup turns the part; one that looks at a side has it upright, where none
  of this holds, and is not noted.
- **Not for sloping surfaces**, for the reasons in (b).

### In the app

The stock's panel has a Material card: the kind, the wood (a species with
its density beside it, or a density typed in) and the grain, from lists,
with a line saying what a run makes of them. A grain given is drawn as faint
lines along it on the stock's underside, with the stock's outline: the
outline's colour laid a share of the way over the view's background, so on
any palette it reads fainter than the outline and still shows. (It was drawn
on the stock's top at first, where it lay over the part and the paths and
got in the way of looking at them; the underside is under all of it.)

**A material changed reads the run again, keeping every path.** The app reads
the chips on every run and shows them: the block under the playhead, the
path coloured by chip, the Analyze tab and the checks. All of them are worked
out from a run's result as the job stood when it ran: the window is applied
when the scene is built from the result, and the checks when the run is
checked. So a run made before the material changed is out of date
(`SetupInputs::material_is_now`; since decision 0086, the stage keys' `read`),
and the app makes it again. No path
depends on the material (but a grain finish's on the grain: see the
amendment at the end), so what shapes the cuts is unchanged and the run
keeps every operation, its path and the material it left
(`Plan::Keep`): nothing is worked out again, the simulator does not cut
again, and no program moves; what the run says of them is read anew against
the new material. That is the run's own route, the one a run kept after
another operation changed takes, rather than a second one: a scene and
checks put right in place would be a copy of it. Only the grain drawn on
the stock follows without a run, its outline drawn anew. A reading kept to
compare on the Analyze tab stays as it was kept. CC240 is one of the
checks' findings, at a move, so it is marked on the path and listed on the
Analyze tab with *show me* like every other.

## Result

**Against what it is by hand** (`load/tests.rs`). Each kind's window is its
chart's at the chart's diameters, and soft plastic has none. A side cut
leaves its wall on the side its material is, a slot on both, a plunge on
neither. A wall's line turned 30° clockwise from the grain is 30° against it
whichever way along either the tool goes, and with it for a counter-clockwise
spindle. Round a disc, anticlockwise with the grain along X (360 straight
moves, 0.1 mm cells, swept as a run sweeps them), the walls noted come to a
third of the way round within 1%, the longest stretch a sixth of the way round within 2%,
in the first or the third quarter.

**On the rail jig** (`examples/rail-jig.camcraft`, its tools given two
flutes, the stock hard maple with its grain at 30°, `camcraft job --chips`):
the chips lines say they are held to hardwood's window; the pocket clearing has
no wall noted; the parallel finish has 80 mm of wall noted
against the grain, its longest stretch 77 mm along the stock's own side,
where the roughing left the margin, and 8 593 mm more cut climbing, not
noted (10 033 mm before the reading came to count a cell the side reads only
where the tool goes on to cut it, decision 0056). Before a wall had to be kept by its operation, the pocket clearing
had a fifth of its length noted (79 749 mm), all of it the sides of rings the
next ring cleared.

**What it changes**: nothing a run makes. The engagement keeps two flags a
move more, the windows of a stock that does not say are hardwood's as
before, and the golden tests, which read the chips, post every kept job as
recorded on Windows and Linux.

## What is not done

- **Sloping surfaces**, case (b) above.
- **Tear-out at the end of a cut across the grain** (blow-out where a cut
  leaves the stock's edge): a different defect, not the grain's angle to a
  wall.
- **A density for a kind**: a stock that gives only its kind has none, and
  stage 4 needs one; none was found on the handbook's footing for boards and
  plastics.
- **A wall the side does not reach**: a ball's wall lower than its radius is
  cut by its profile, not its side, and is not read as a wall.
- **The second family of charts** is not offered; a user's own window
  (stage 3) is where a user's bits and woods are measured.

**Amended 2026-12-07: no stage reads the density.** [Decision
0083](0083-metals.md) found that wood gives no power a person could act
on, so `load::cutting`, with `cutting_figure` and `PER_DENSITY`, was taken
out of the code, and the stage 4 this record planned for wood is not
planned. A stock still keeps its species or density (`Material::density`);
nothing a run makes reads it.

**Amended 2026-12-03: one operation's paths follow the grain.** "No path
or program depends on any of it" stopped being true when the grain finish
came ([decision 0067](0067-grain-finish.md)): it lays its lines along the
stock's grain. The app still took a change of material, the grain included,
to move no path, and kept every operation: with the grain turned, a grain
finish made again kept its lines along the old grain (found by reading the
code, and confirmed by a test, `the_grain_turned_lays_a_grain_finish_again`).
Now the engine says which operations' moves the grain can change
(`camcraft_core::run::grain_shapes`: the grain finish, and no other), and
reads the grain for the moves only through it; the app works such an
operation out again when the grain changes, and every operation after it,
which cuts what it left, and keeps the rest as above, read anew. The kind, the
species and the density still change no path.
