# 0054 — The chip a tooth takes

**Status:** decided, 2026-11-25 · **Milestone:** 0.13.1

## Question

What decides whether a cut in wood goes well is mostly the chip each tooth
takes: too thin and the edge rubs, heats and dulls, and may burn the wood;
too thick and it tears out, and a small bit may break. Forces and power in
wood are small next to what a router's spindle and bit take, so a model of
force says little that a model of the chip does not. The chip follows from
two things a run already has: how much of the tool is in material on each
move, which the simulator knows, and the speed the machine really reaches
there, which a machine's motion gives
([decision 0053](0053-how-a-machine-moves.md)). Where the feed drops, in
corners, reversals and plunges, the spindle does not, and the chip thins. How
is the chip worked out on every move, against what, and what does a run say
of it?

## What was known

- **The chip at an element of the edge.** In milling, an element of the edge
  at angle φ into its cut takes `h = fz · sin φ`, `fz` the feed a tooth
  (Altintas, *Manufacturing Automation*, 2nd ed., 2012). Generally, for an
  element of any tool shape, the chip is the feed a tooth along its direction
  of travel projected on the element's outward normal (Berglind, Plakhotnik
  and Ozturk, Procedia CIRP 58, 2017, on a tri-dexel engagement map).
- **Chip thinning.** Cutting a radial width `ae` with a tool of diameter `D`,
  the thickest chip is `fz · sin φ`, `φ = acos(1 − 2·ae/D)`.
- **Engagement from a height field.** A Z-map gives each footprint cell whose
  material stands above the tool as an engaged point of the tool's profile
  (Kim, Cho and Chu, Int J Mach Tools Manuf 40, 2000). The chip itself is far
  thinner than a cell: simulating it needs cells of 5 to 10 µm (Miers et al.,
  a voxel model of milling). So the grid gives the engagement and geometry
  the chip; the error in a radial width is about half a cell.
- **What the chip should be.** A bit maker's published chip-load chart for
  solid carbide spiral bits in hardwood, cutting at most one diameter deep:
  1/8 in 0.08–0.13 mm a tooth, 1/4 in 0.13–0.18, 3/8 in
  0.15–0.20, 1/2 in 0.18–0.23, at one diameter deep; at two diameters the
  chip load cut by a quarter, at three by half. Makers and practice agree that
  a thin chip runs hot and burns. A new carbide edge is rounded 10–15 µm
  (Torkghashghaei et al., a 2023 review); a chip under about three times that
  rubs (a judgement, not a measurement: no minimum chip for wood is
  published).
- **Slots.** A full-width cut packs its chips: practice gives an upcut bit
  one diameter deep and a downcut bit half of one (bit makers' guides to
  upcut, downcut and compression bits).

## Decision

**What the tool meets comes from the simulator, the chip from geometry**
(`camcraft_core::load`).

- While an operation's path is cut into the material, the simulator shows
  the material as it stands before each move cuts, and says after it how
  deep the move cut, and nothing else changes: the watcher is given the
  material to read, not to change, so the material, every path and every
  program are as before (`Stock::sweep_watched`, `sim::stock::Watcher`).
- **Whether a move met material is the simulator's to say; how, the
  reading's.** A move along which the sweep cut no deeper than a micron met
  nothing, and what was read of it is let go. The side is read just outside
  the rim (below), so a move that comes to rest beside material it never
  reaches reads it: on a user's bowl, 3 359 of the roughing's links down
  onto the start of a pass, each 0.2 mm down and 0.04 mm across at about
  420 mm/min beside a wall 9.8 mm tall, read 23° to 30° of the side in
  material and a chip under 0.005 mm, 80 s in all, and 3 347 of them cut
  nothing. Kept, they were the tallest bar of the roughing's chips.
- Each move is read at the simulator's own step, half a cell, at the middle
  of each step. At each sample the tool's surface is its **profile**, one
  element at each cell of its footprint, at that cell's distance `d` from the
  axis, its normal turned from straight down by the profile's slope there
  (a flat cutter's end level, a ball's turning out to upright at its
  equator); and its **side**, upright above the profile's rim, one element at
  each of as many places round the axis as a cell allows, its normal straight
  out. An element is in material where the material stands above it by more
  than a micron.
- **One rule for every tool**: an element in material cuts where it moves
  into the material, and its chip is `fz · max(0, f · n)`, `f` the unit
  direction the tool travels in, in three dimensions, so plunges and ramps
  cut with the profile's underside, and `n` its normal. For a flat cutter's
  side it is the textbook `fz · sin φ`. `fz = v / (rpm · flutes)`, `v` the
  speed the machine reaches there by its motion (decision 0053), or the feed
  asked where the job gives no motion, and the report says which.
- **The material before the move is right**, not before each sample: a tool
  is convex, so a point of its surface that moves into the material was in
  none of the places the tool held earlier along a straight move. What it
  meets the move has not taken yet; an element that does not cut is never
  counted. The side is read at the cell nearest a point half a cell's
  diagonal outside the rim, so the cell read is one no place of the tool on
  the move before reached.
- **A cell the side reads counts only where the tool goes on to cut it**
  (added 2026-11-26). A cell read outside the rim may be a wall the tool
  runs beside or one it stops short of, which it never cuts: read as it
  was, a roughing 3 mm a level was said to cut 42 mm deep, full width, at
  the end of a pass that stopped against a wall 32 mm taller, and a pass
  along a wall earlier levels left read the wall's height. So each cell
  ahead, within the band the tool sweeps going on as it goes, is asked
  whether the path after the sample, the rest of its move and the moves
  after it, brings the tool over it low enough to lower it, as the
  simulator decides it (`Stock::lowers`, the sweep's own test, piece by
  piece); the path is followed until it leaves the circle within which the
  tool can reach the cell, or has gone round that circle once inside it.
  A cell ahead it does not cut is no material it meets: not in the arc, no
  chip and no depth. A cell beside the band is in the arc, as the side at
  its flank is in material along a wall as along a strip it takes, but no
  measure of how deep the cut is, even where the path goes on to cut it
  (amended 2026-11-27, below). How deep the material stood is taken only
  from the cells ahead the tool cuts. A run links its path over the material as it
  cuts it, so what follows the moves known so far is not yet known: a move
  whose samples wait on it is kept back, in order, until the next moves
  come, and the end of the path settles the rest; read whole or a move at a
  time, the reading is the same.
- **Kept per move, little**: each sample's largest `f · n` to a 255th, and
  the move's deepest material it cuts above the tip, its side's largest arc of
  engagement (π across a slot), and how deep the material stood where the
  cut was full width (the side's arc at least 95% of the half circle ahead, a
  cut 99.4% of the diameter wide). Nothing of speed is kept, so a change to
  the machine's motion needs no new run: the chips are worked out when asked
  (`Chips::of`), each move's largest, its time in material below, inside and
  above the window, and the operation's in all. That is where the app's
  colouring of a path by its chips, a later stage, reads them. Where a move
  starts among its samples is kept in 32 bits: a move past that is not
  kept, and the chips line says how many were not read.

**The window** is one small table, `load/window.rs`, so that a later stage
can put a user's own in its place; nothing is entered by a user, and the
tool's diameter, flutes and the spindle speed are already in a job.

| | Least (mm) | Most (mm) | Source |
|---|---:|---:|---|
| 1/8 in (3.175 mm) | 0.08 | 0.13 | the chart above |
| 1/4 in (6.35 mm) | 0.13 | 0.18 | the chart above |
| 3/8 in (9.525 mm) | 0.15 | 0.20 | the chart above |
| 1/2 in (12.7 mm) | 0.18 | 0.23 | the chart above |

Between rows the window is straight between them, and past the chart's ends
it goes on along its first two or last two rows: a 1/16 in bit is given
0.055–0.105 mm, a 3/4 in one 0.24–0.29 mm. Neither is the chart's; both are
said to be extrapolated here. The least is never under 0.03 mm, three times a
new edge's rounding. Deeper than one diameter, the most is cut as the chart
says, by a quarter at two diameters and half at three, straight between and
no more past three, and never under the least.

**A run reads it when asked** (`Control::read_chips`; the command line's
`camcraft job --chips`). Reading what the tool meets costs about what the
simulator's own sweep does on a 3D finishing pass, whose every sample reads
the profile over the whole footprint, and a run of the jobs kept in the
repository took a fifth to a half longer with it (see *Result*), past the
15% a run may grow by for it unasked. Not asked, nothing is read, kept or
said, and the run is as before. The golden tests post every kept job reading
it, so the programs they hold are those of a run that reads it, and hold
what each tool met the same on one thread and on eight.

**What a run says.** After each operation's line, a line of its chips: the
time it spends in material, the share of that time and of that length below,
inside and above the window, and the largest chip and where it is, in the
setup's coordinates:

```text
rough: chips at the feeds asked: in material 3.3 min, of that time 100% below, 0% inside and 0% above the 0.124 to 0.174 mm window for a 6.00 mm bit, of that length 100%, 0% and 0%; largest 0.042 mm at X-8.578 Y2.946 Z7.000
```

(the held slotted job, its tool given two flutes.) A tool that does not say
how many flutes it has gets no chips, and says
so, as the app's chip-load field does. Two notes, not failures: the model
gives risk flags, not predictions, and neither says a part will burn or a
bit break.

- **CC238**: more than a quarter of an operation's time in material cuts a
  chip under its bit's window, where an edge is likely to rub rather than
  cut, naming the move that spends longest so, at its thinnest chip; only
  for an operation whose strategy clears material (`Uses::clears`: adaptive
  clearing, 3D and 2D, pocket clearing, a 2D pocket and facing). The window
  is a chart for cutting into the stock; a finish takes a thin chip by
  design, and the note would be raised on every one and mean nothing. A
  finish still has its line of chips. A quarter is a judgement: more than a
  pass's corners and reversals come to where it otherwise cuts as its bit
  wants, and few enough that the note means something.
- **CC239**: full-width cuts deeper than half the bit's diameter, the
  deepest named, for every operation. A job does not say which way a bit's flutes lift its chips,
  so the stricter rule, a downcut bit's, is used, and the note says so; an
  upcut bit is held to one diameter in practice. The depth is what the move
  takes; how deep the slot the tool stands in is, which chips packing over
  several laps of a ramp or helix would answer to, is not measured. A depth
  is past the line only by more than the reading can tell, a micron
  (`load::deeper_than`, added 2026-11-26), and a chip is out of the window
  only by more than it is known to, half a 255th of its chip load
  (`load::chip_known`). The window's cut past a diameter deep is straight
  between its rows, with no step for a rounding to cross.

## Result

**Against the closed forms** (`load/tests.rs`), read from the material as a
run reads it, a 3/8 in tool:

| Case | Cells | Chip, read against exact | Arc, read against exact |
|---|---:|---|---|
| Flat side, radial width 0.5 / 1.0 / 1.778 / 3.0 mm | 0.05 mm | −0.25% / −0.11% / +0.42% / −0.05% | +0.4° / +0.4° / +0.7° / +0.4° |
| The same | 0.132 mm | +7.7% / +3.9% / +1.1% / −0.6% | +3.0° / +2.5° / +1.6° / 0.0° |
| Flat side, width R and more | either | within 0.01% | within 0.5° |
| Ball level, 0.2 to 4 mm deep (`fz · √(a(2R − a))/R`) | 0.05 mm | −1.2% to 0.0% | |
| Ball down a ramp, 5° to 80°, 0.2 to 4 mm deep (`fz · sin(α + ψ)`) | 0.05 mm | −0.9% to 0.0% | |
| Flat end, straight down | 0.1 mm | exact | |

The side reads its material a little outside the rim, so a narrow cut reads
a little wide: its error is the research's half a cell of radial width,
`cell / (4·width)`, and less than that above a millimetre. A cut exactly the
tool's width with its far wall at the rim reads 166° to 174° of 180°, still
full width. A tool running along a wall it has already cut reads nothing:
the side counts only from a width as great as its reading strays, a cell
and a fifth.

**Against the roughing's own arc.** On the same material, the arc the
constant-load roughing works out exactly from its regions and the one read
from the cells agree within 1.7° at widths 0.6 to 4 mm on 0.1 mm cells
(30.8° against 29.1° at 0.6 mm, 52.1° against 51.2° at 1.778 mm, 80.5°
against 80.8° at 4 mm), read at a sample or along a pass, cells ahead asked
whether the tool cuts them, alike. Run on the slotted boss with nothing left
for finishing, the middle of the arcs read on 9 424 level cuts is 51.3°
(54.5° on 9 502 before cells were asked whether the tool cuts them),
against the 53.1° the roughing steers by; its helixes bore down full width,
deeper than half the tool, and with slot clearing the slots run full width
along the levels, 392 mm against 72 mm without it, each leg of a slot's
ramp as deep as it goes down, so that 43 mm of them are deeper than half
the tool (320 mm before: a slot's walls above the leg were read as its
depth).

**Walls the tool does not cut** (2026-11-26). Read before the tool was
followed on, a flat tool along the bottom of a channel its own width, taking
3 mm between walls 40 mm above its tip, read 40 mm deep, and one taking a
strip 1 mm wide along a wall as tall read the same; now each reads 3 mm, and
the strip the same arc as with no wall there (38.21° on 0.05 mm cells,
40.34° on 0.132 mm, against 37.81° exact). A pass taking 3 mm that stops
against a wall 40 mm tall squarely ahead reads 3 mm, and the strip's arc,
not full width; a slot truly 40 mm deep still reads 40 mm. Decision 0056
gives what this moves on the kept jobs.

**A slot's walls** (2026-11-27). A cell beside the band counted toward the
depth where the path after the sample went on to cut it, and a full-width
cut's depth was the deepest cell it met. A slot's laps run between walls
the passes that widen it take next, so they read the walls' height, the
slot's whole depth, as the depth of a full-width cut; and at the end of a
slot, a corner of its wall the next move drives into was read as the depth
of the lap's whole width. On the held slotted job 3 moves read 5 mm deep,
full width, while the simulator took the equivalent of 0.29 to 0.66 mm of
material, full width, along them; on a user's bowl 86 moves of its slots
read the level's depth, 5.7 mm, while taking 0.07 to 2.06 mm, the most a
slot's lap goes down being 2.1 mm. No move counted took even 80% of the
depth read.

Two rules now. A cell beside the band is never a measure of the cut's
depth, whatever cuts it later: a wall the tool runs beside or stops short
of reads nothing, as before, and so does one a later pass takes. And the
depth of a full-width cut is how deep the material it cuts stands
everywhere across it: the least of the cells ahead, within the band, it
goes on to cut, at a sample whose side is in material across the whole
width, the deepest such over the move. A slot's lap reads the layer it
takes; a slot truly cut full width and deep reads its depth, as every cell
across it stands that deep. The deepest cell a move meets, the move's
depth, stays the most of the cells ahead it cuts, so the last samples of a
lap read the corner the next move drives into; the depth classes, the Info
panel's cut row and the colour by depth read that, without the walls beside
it. A helix or a ramp lap reads the layer it takes a turn, not the bore it
stands in, as this decision always said it should.

CC239 before and after: the held slotted job 3 cuts, 22 mm, 5 mm deep,
and none; the held dish (its tools given two flutes) 8, 142 mm, its
helixes' turns, and none; the user's bowl as saved 86, 157 mm, and none;
the same bowl roughed as decision 0064 proposes 106, 191 mm, and none. In
`run::tests_slotted` the helixes and slots still cut full width, 541 mm
down and 1 245 mm along, none of it deeper than half the tool across its
width. A slot cut full width 40 mm deep into a block still reads 40 mm and
is noted (`load::tests::a_deep_slot_reads_deep`); a slot ramped round a
loop and widened, and one widened from its end, read each lap's layer
(`a_ramped_slots_laps_read_their_own_layer`,
`a_slot_widened_from_its_end_reads_its_laps_layers`); read as before, the
first's lap at the level read the 6 mm wall beside it as its depth, and the
second's laps were full-width cuts 5 mm deep. No program moves: the reading
watches the cut and changes nothing it cuts.

**What it changes**: nothing. The watcher is given the material to read; a
run asked and one not asked leave the boss's material the same bit for bit
and the same path, and the golden tests, which read it, post every kept job's
programs as recorded on Windows and Linux. What each tool met is the same on
one thread and on eight.

**What it costs**, measured on this PC on ten threads, the fastest of three
runs of `camcraft job` each way, before cells were asked whether the tool
cuts them (decision 0056 gives the app's figures since):

| Job | Not read | Read | More |
|---|---:|---:|---:|
| rail-jig | 12.2 s | 14.9 s | +21% |
| sheet | 0.47 s | 0.59 s | +25% |
| dish | 3.6 s | 4.3 s | +18% |
| ops-3d | 5.1 s | 7.9 s | +54% |
| passes | 13.6 s | 20.4 s | +50% |
| slotted | 1.33 s | 1.53 s | +15% |
| a user's bowl | 67.7 s | 74.9 s | +11% |

Operation by operation, reading costs from a tenth of the simulator's sweep
(a flat cutter's level passes, which read only the side) to as much again
(a ball's 3D finishing, whose every sample reads the profile over the
footprint): on the user's bowl 0.9 s against a 3.2 s sweep for the
roughing, and 3.5 s against 7.6 s for the 3D spiral, its samples read side
by side.

**On a user's bowl** (its machine's fitted motion, 700 mm/s², 0.006 mm), the
roughing, a 3/8 in two-flute flat at 18 000 rev/min and 5 842 mm/min, cuts
its largest chip, 0.162 mm, only where it cuts full width; on its side at
its 1.778 mm load it takes 0.127 mm at the feed, and less where the machine
is slower, so nearly all its 15.3 min in material (more than 99.8%) is
under the chart's 0.15 mm, and CC238 is raised, as the research foresaw for
a two-flute bit at this load. Under 0.005 mm it spends 4 s, on moves that
each cut material. Its 3D spiral, a 3/8 in ball at 0.051 mm a tooth, takes
0.02 to 0.03 mm, all of it under, and as a finish is not noted. With slot clearing, the slot
round the bowl and its helixes are full width as deep as a level, up to
9.8 mm, and CC239 names them; without, the helixes and the cuts out of them
still are. (Measured before cells were asked whether the tool cuts them,
and not since: a slot's legs now read as deep as each goes down.)

## What is not done

- **No colouring of the path by its chips in the app.** The chips are
  reachable from each operation's result for it. (Done since: the app reads
  them on every run, shows them under the playhead and colours the path by
  them, [decision 0056](0056-what-the-tool-did-in-the-app.md).)
- **No user window.** The window is a maker's chart for hardwood, not the
  user's bits in the user's woods; a later stage takes a user's own, from a
  ladder of test cuts if a user makes one, the chart staying the default.
- **No window for finishing.** The chart is the chip load for cutting up
  to a diameter deep; a finishing pass at a light stepover takes chips far
  under it as it is meant to, so its chips are reported and not noted.
  Whether finishing wants a window of its own is for the owner's test cuts.
- **Not read on every run.** Reading within the simulator's own sweep,
  which already visits every cell under the tool at every step of a sloping
  move, would cost a small part of what reading afresh does; that is the
  way to reading it on every run. (The app reads it on every run as it is;
  decision 0056 says what it costs there, and what reading within the sweep
  would take.)
- **No material, no grain**, no power, force or deflection, and no feed
  changed to hold a chip. (The stock's material and grain came after:
  [decision 0061](0061-what-the-stock-is-made-of.md).)
- **Which way a bit's flutes lift chips** is not in a job, so the slot rule
  is a downcut's for every bit.
- **The grid's edge.** An arc of engagement is found to about a cell's width
  at the rim; on a ball finishing a thin layer, a cell is a large share of
  how far its contact reaches.
