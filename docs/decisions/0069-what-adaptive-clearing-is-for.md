# 0069 — What adaptive clearing is for, measured

**Status:** proposed, 2026-11-29: for the owner to accept, change or reject.
It changes no program; it reads what a run already reads and says it ·
**Milestone:** 0.14.0

## Question

The owner stopped the adaptive rework (decision 0066): "i have no idea from a
picture if it's correct. you seem to be confused about what is correct. we
need to figure out how adaptive clearing should work and what the resulting
toolpath should do. what is the point of adaptive clearing? we created a
'model' that gives us info on cuts right? use it." Changes were being judged
by pass counts and pictures. What is an adaptive path for, and how is a path
measured against that, from the cut model camcraft already has (the reading
of what the tool meets, decisions 0054, 0056 to 0058, 0064)?

## The purpose

Adaptive clearing removes the bulk as fast as the bit and the machine safely
can, leaving an even, known amount for the finish, by keeping the load on the
bit the same everywhere so the whole flute can be used.

So a path is held to three requirements, each a yes or a no with the figure
behind it, and measured by one objective, with three sets of figures that
say where it stands. Every later stage of the rework (the feed from the cut,
passes built from the material's edge) is accepted or rejected by them.

## The scorecard

`Scorecard` (`crates/camcraft-core/src/load/score.rs`) is worked out from an
adaptive operation's path, what its tool met as the run read it
(`load::Engagement`), its chips (`load::Chips`), what adaptive clearing said
of itself (`AdaptiveReport`), the stock it left on the part
(`load::skin::Skin`) and its time at the feeds asked and on the setup's
machine. The session works it out for each adaptive operation, 3D and 2D,
wherever a run reads what its tools met (`scorecard::cards`), keeps it with
the run (`Ran::cards`), and prints two lines of the run's report for each,
after the guards' line; the proof measurement (decision 0066) prints it as
36 more columns. It decides nothing: no check reads it, and no program
moves.

What the operation asked is the yardstick (the owner's decision): its load
`L` (`passes.stepover`), its stepdown `ap` (`passes.stepdown`; where it
gives none, as deep as any of its cuts went), its cutting feed `f`, and the
arcs of decision 0007, the target `φt = acos(1 − L/R)` and the limit, the
arc of twice the load (a full slot past a load of the radius).

### 1. Never over the limit

**The largest cut.** The cut's cross-section square to the way the tool
goes: what it took (each move's `removed`, the simulator's) over how far it
went in material (each move's length by the share of its samples in
material), gathered over consecutive moves in material until they have gone
eight cells of the raster (`BITE_CELLS`): the simulator's volume of a move is
its cells' columns, known to a cell's width of the band it cuts, so over
eight cells of travel to an eighth. Against the target's cross-section
`L · ap` and the limit's, the limit's width `R (1 − cos φlimit)` by `ap`.
Entries, slot laps and links are included: a helix or a slot lap is full
width, and by decision 0064 its lap takes the preset's depth, so its
cross-section is the target's, not the limit's arc. A bite is over the limit
where its cross-section is more than the limit's by more than a cell's
width of band by the stepdown. The answer is yes where none is.

A first form took the cross-section from the arc, the side's width at the
move's most arc by how deep its material stood: it was tried and is not
used, as the arc reads material the move does not take. At a helix's foot
the side reads the bore's walls all round, which the passes after it take,
and the light pocket's helix read 30 mm² (the tool's width by the slab's
5 mm) where its lap takes about a millimetre.

**The most arc at a level.** Also given, as the steering holds it: the most
arc of the side in material on a cutting move at a level, against `φt` and
the limit.

**An inside corner's arc is real, and the reading reads it short.** The
light pocket's most, at its corner (X−11.995 Y−6.995, the tool touching both
walls), read on rasters of 0.0316, 0.025, 0.0183, 0.013 and 0.0092 mm, is
40.7°, 54.1°, 76.9°, 85.4° and 90.6°. Worked out by geometry apart from the
reading, on the light pocket's own path densified to 0.01 mm (the material
the block less every disc swept before at or below the level, each place
just outside the rim that nothing before reached and something after does),
the move into that corner takes 98.3° at its own level, 5.4 times the
target's 18.2° and 3.8 times the limit's 25.8°; the opposite corner 55.2°.
So the arc there is engagement, and the reading rises towards it from below
as the raster resolves what earlier passes left there. On a case known by
geometry (`load::tests_score::an_inside_corner_reads_its_own_arc`: a pass
at a fortieth of the tool round a pocket's corner), the arc is 53.9° at a
sharp corner (three times the load's: the side's own and the material ahead
either side of the way it goes) and 90.7° at a corner rounded to the tool's
radius, as a pass before leaves it, and the reading reads 42.5° to 45.7° and
77.3° to 81.0° on rasters from 0.0316 to 0.0092 mm: short by a fifth at
every raster. It reads a move at the middle of half-cell steps and the side
a cell beyond the rim, both a share of a cell, so the wedge ahead that a
step into the corner takes is missed by a share that does not shrink with
the cell. The reading's arc at a corner is therefore a floor on the true
one, within a quarter of it; the requirement is held by the cross-section,
which reads the volume taken.
**The raster.** The reading finds the material's edge to a cell, and an edge
moved `δ` square to the way the tool goes moves the arc by `δ / (R sin φ)`;
it reads the side at a place round the axis each cell, so the arc is also
counted to a place, `c / R`, at either end. A cell `c` reads the arc to
`c / (R sin φ) + 2c / R`. The arc must tell the target from the limit, and
the limit's arc is at least √2 times the target's (the least as the load
goes to nothing); a quarter of that gap is `0.1 φt`. So the cell is

`c = 0.1 · φt · R sin φt / (1 + 2 sin φt)`,

`sin φt` taken at a quarter turn past one: an eighth of the load at a
fortieth of the tool (0.018 mm for the light pocket's 0.15 mm load on a 6 mm
tool), 0.10 mm at a quarter of it, 0.16 mm at half. A test reads a flat
cutter's side on a raster at that cell at loads from a fortieth of the tool
to half of it, and every arc is within a tenth of the target's (+5.2% at a
fortieth, the worst).

Where the run's own cell is finer, the run's reading is the raster. Where it
is coarser, the run's line says so, with the cell its load asks, and the
proof measurement reads the operation again (`run::read_finely`); a run
does not, as the app reads every run's chips and the reading again costs
what the table's `fine_s` says (below). Read again, the setup's
material made again at that cell over the ground its tool covers (its path's
extent and the tool's radius and two cells round it), the operations before
it cut into it as they were, and its own path cut into it with the same
reading the run makes, `Recorder`. The same measure, finer: no second model
of the cut. The raster is given at most 16 million cells, a quarter of what
a run's material may have; past that its cell is coarsened to fit and the
scorecard says the cell it was read at. Where the cell read at is coarser than
the load asks, the first requirement's answer is not known, and is said so.

### 2. Nothing reachable left, and the skin even

What the tool could reach and left, as CC248 says it (`AdaptiveReport`'s
`left_mm2` and `left_mm3`): yes where nothing is.

**The skin**, the stock left on the part, measured square to its surface,
not as a height: over a steep wall a height above the part reads the wall's
whole height where the stock beside it is the stock to leave.

*What was asked* is the operation's envelope. Adaptive clearing leaves
radial stock  and axial  by cutting with its tool grown by the
rounded cylinder S(b, a): a cylinder  − m across and  − m tall
grown by a ball of m = min(a, b) (cutter::allowance, where that shape
is chosen and why). So what it is asked to leave is the part grown by
S(b, a). Seen from above, as a 3-axis tool sees it, the part is its top
surface and everything under it, and the grown part is too: its top at a
column is the highest of the part's top within  of it, each raised by how
high S stands at that distance ( within  − m, then
 − m + √(m² − (r − b + m)²) out to ). That is built on the stock's
grid from the part's top laid out on it, and no lower than the lowest level
the operation cut to, below which it is asked to leave everything.

From points spread over every face of the part that faces up or sideways
(two cells or a thirty-second of the tool apart, whichever is further: the
stock left varies over a level's step, not over a cell, and the measure is of
an area), each ray out along the face's normal is followed from the point to
where it first leaves the simulated material (*what is there*) and to where it
first leaves the envelope (*what was asked*), each found by steps of a cell
and then halved down to the reading's micron. What is there past what was
asked is the *excess*. A wall's foot under the stock left on the floor
beside it is inside the envelope for as long as it is in the material, at
any slope of wall, and has no excess; no rule for walls is needed. A face
faces down, and is not measured, where its normal points down by more than
its corners' rounding allows (a mesh's corners come as single floats, so an
upright wall's normal tilts by up to 2⁻²⁴ of their size over its shortest
edge). A point counts where the operation worked there: some column out
along its ray was lowered by it, and the material before it went further
out than the envelope. A point is followed out no further than the slab's
depth, the stock to leave and the tool's diameter together; one with more
material than that and less asked is not skin but material left, told as an
area apart. Given: the least, the median by area and the most of what is
there; the median of what was asked; the most excess, and where; the share
of the area with more excess than the tolerance and a cell (what is there
and what was asked are each a column's edge, known to half a cell); the area measured; the area past the reach; and, for comparison, the
most as a height over the faces that face up. Only for 3D adaptive: 2D
adaptive's part is an outline. Points are kept to tiles of 16 cells where the
operation lowered any cell, and one round them; the envelope to those tiles
and as far round them as a ray goes.
### 3. A path no guard changed

The guards, caps and fallbacks that changed the path, as CC247 says them
(`Guard::tells`, decision 0066), and how often: yes where none did.

### 4. Efficiency

`E = V / (Q · T)`: the material it removed as the run's reading found it
(each move's `removed`, the simulator's), over the target removal rate
`Q = L · ap · f`, over the time it takes, every move of it, rapids at the
rate the app takes where no machine says (5,000 mm/min). Given at the feeds
asked, and on the setup's machine where it has one, from the same plan of
its motion the run's line takes its time from.

### 5. Where the time goes

**How hard the bit works.** The moves in material are gathered into
stretches of one kind of cut (below) at least a tool's diameter long, so that
a move shorter than the simulator's cell is not judged on its own; each
stretch's removal rate against `Q` puts its time and material in a band: at
the target (three quarters of it or more), a quarter to three quarters,
under a quarter. The rest of the time is in air at the feed (a move's share
whose samples met nothing; of it, the time down entries), or at the rapid
rate. On the machine where there is one.

**By kind of cut**, of time and material: full width (a slot's laps, a
helix; the reading's full-width depth), the side at the slab's full depth
(within the tolerance), at half the slab's depth to full, a quarter to half,
under a quarter, entries (ramps, helixes and plunges not full width), and
links. The slab's depth is what the levels were spaced at, evenly from the
top no more than a stepdown apart, which adaptive clearing now keeps in its
report (`AdaptiveReport::slab`): a user's bowl asks 6.35 mm and its slabs
are 5.715 mm deep, so judged against the stepdown asked no side
cut of it was at full depth.

These bands only describe; they decide nothing, and no limit is drawn from
them.

### 6. The chip

The chip a tooth takes, at each sample, over the chip the move's own feed
asks of a tooth, as shares of the time in material (`score::AS_SET`): under
half, half to nine tenths, about what was set (within a tenth), over. The
chip is `fz · (f · n)` at the speed reached (decision 0054) and the chip
asked `fz` at the move's feed, so the share is the sample's `f · n` by the
speed reached over the feed asked: it needs neither the flutes nor the
spindle speed, which the proof parts' and held jobs' tools do not all give. At the feeds asked a flat cutter's side takes
`sin φ` of it by chip thinning, 0.87 at a quarter of the tool, so a pass at
the load is "half to nine tenths" and a slot "about as asked"; a chip over
what was asked can come only from a feed chosen from the cut, a later
stage's. And against the bit's window (decision 0054), below, inside and
above, where the stock says what it is made of.

## What it cannot see

- **Force, power and the bit's bending are not modelled.** The cross-section
  and the removal rate are their proxies at a fixed feed; a cut as large as
  the target's at a thicker, shorter chip is not told from one at the
  target.
- **The raster's limit.** The arc is known to what its cell gives, at most a
  tenth of the target's where the raster is the one asked; where 16 million
  cells do not cover the ground at that cell, or the run's cell is coarser
  and the reading is not done again, less; and in an inside corner the
  reading's arc is short of the true one by up to a quarter at every cell
  (above). A cut's cross-section
  is a mean over eight cells of travel: a peak shorter than that is spread
  over it. Material is kept a column a cell, so the skin is known to a half
  cell on a wall.
- **Acceleration where no machine is set.** At the feeds asked every move is
  at its feed at once; only the machine's plan says what a short move
  really takes.
- **What earlier operations left** is cut again on the raster from their
  paths, as the run cut them; their reading is not.

## Tests: cases whose answer is known

`load::tests_score`, a 6 mm flat, a load of 1.5 mm, a stepdown of 3 mm,
1,200 mm/min, on a 0.05 mm grid:

| case | measured | by construction |
|---|---|---|
| a pass at the load and the full stepdown | efficiency 0.794, all its time in material at the target, cross-section 0.975 of the target's | 0.796, less its 0.37 s in air; 0.977, its end's half segment over its length in material |
| the same at half the depth | 0.397, a quarter to three quarters | 0.398 |
| half the load wide | 0.391; its chip 0.758 of the load's | 0.392; `sin φ` 0.764 |
| a full-width lap 1 mm deep | cross-section 5.923 mm², all of it full width, its rate 1.333 of the target's | 6 mm², 4/3 |
| through air | efficiency 0, all its time in air | 0 |
| a 45° slope, 1 mm left square to it | least 0.982, median 1.000, most 1.018 mm, asked 1.000; as a height 1.439 | 1 mm; as a height √2 |
| the 45° slope, radial 1 mm and axial 0.5 | asked 0.854 mm, left 0.854, 0.3% of it past |  .5·sin 45° + 0.5 = 0.854 (a blend by the normal would ask 0.75) |
| a pocket's wall on its floor, 0.5 mm each, left as the envelope | nothing past what was asked, the wall's foot included | 0 |
| the same wall left 1 mm thick | 5.0 mm past, on the floor under the wall's outer half millimetre | the wall's 5 mm and the floor's 0.5, less 0.5 asked |
| the raster, loads a fortieth to half the tool | arcs within +5.2% to −1.2% of the target's | within 10% |

## The baseline

The proof measurement (decision 0066) on this branch, on main's behaviour at
0f2dd79 (no path moved), every proof part, the held jobs that use adaptive
clearing and a user's bowl (its job and model outside the repository, run
as `CAMCRAFT_PROOF_EXTRA`; ratios and shares only). No job's machine says how it
moves, so efficiency is at the feeds asked only. `raster mm` is
the cell the first requirement was read at: the run's own where it is as
fine as the load asks, else the raster read again; the full sheet's 16
million cells over its ground give 0.54 mm, coarser than its run's 0.27, so
it is read at the run's and its first requirement is not known (its load
asks 0.022 mm). `%t` are shares of the time, `%m` of the material removed.
`card s` is what working the scorecard out adds to a run, as a run does it,
in seconds on ten threads; `fine s` with the reading done again on the
finer raster.

### The requirements

| job | 1 within | cut/target | cut/limit | bites over | arc/target | arc/limit | raster mm | 2 nothing left | left mm³ | skin least | median | most | asked | most excess | % over | past reach mm² | most as height | 3 no guard |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| rib-comb | yes | 1.473 | 0.736 | 0 | 1.241 | 0.827 | 0.0500 | yes | 0.0 | 0.00 | 0.00 | 0.00 | 0.00 | 0.00 | 0.0 | 0.00 | 0.00 | no |
| fin | yes | 1.327 | 0.663 | 0 | 1.533 | 1.022 | 0.0416 | yes | 0.0 | 0.00 | 0.00 | 0.04 | 0.00 | 0.04 | 0.0 | 0.00 | 0.00 | no |
| taper | yes | 1.300 | 0.650 | 0 | 1.220 | 0.813 | 0.0395 | yes | 0.0 | 0.00 | 0.01 | 0.03 | 0.00 | 0.03 | 0.0 | 0.00 | 0.00 | yes |
| free-ring | no | 2.291 | 1.146 | 8 | 1.523 | 1.015 | 0.0410 | no | 0.0 | - | - | - | - | - | - | - | - | no |
| busy-level | yes | 1.415 | 0.707 | 0 | 1.495 | 0.997 | 0.0646 | no | 0.0 | 0.00 | 0.00 | 1.00 | 0.00 | 1.00 | 0.0 | 0.00 | 1.00 | yes |
| light-pocket | no | 14.903 | 7.452 | 15 | 4.248 | 2.991 | 0.0183 | no | 0.0 | 0.00 | 0.00 | 1.40 | 0.00 | 1.39 | 7.6 | 0.00 | 0.00 | no |
| light-outside | no | 3.502 | 1.751 | 23 | 1.435 | 1.010 | 0.0183 | yes | 0.0 | 0.00 | 0.02 | 0.10 | 0.00 | 0.10 | 8.4 | 0.00 | 0.00 | yes |
| pocket-10 | yes | 1.168 | 0.584 | 0 | 1.365 | 0.947 | 0.0316 | no | 0.0 | 0.00 | 0.00 | 1.43 | 0.00 | 1.42 | 8.3 | 0.00 | 0.00 | no |
| pocket-40 | yes | 0.889 | 0.444 | 0 | 1.061 | 0.656 | 0.0316 | yes | 0.0 | 0.00 | 0.00 | 1.33 | 0.00 | 1.33 | 7.8 | 0.00 | 0.00 | no |
| full-pocket | yes | 0.837 | 0.837 | 0 | 1.002 | 1.002 | 0.0316 | yes | 0.0 | 0.00 | 0.00 | 1.34 | 0.00 | 1.33 | 7.5 | 0.00 | 0.00 | no |
| cavity-left | yes | 0.000 | 0.000 | 0 | - | - | 0.0316 | yes | 0.0 | - | - | - | - | - | - | - | - | yes |
| full-sheet | not known | 15.260 | 7.630 | 1071 | 1.822 | 1.238 | 0.2696 | no | 0.0 | 0.00 | 0.00 | 0.33 | 0.00 | 0.27 | 0.0 | 0.00 | 0.00 | yes |
| gentle-circle | no | 2.326 | 1.163 | 4 | 1.619 | 1.096 | 0.0707 | yes | 0.0 | 0.00 | 0.01 | 0.10 | 0.00 | 0.08 | 0.0 | 0.00 | 0.00 | yes |
| chorded-rounded | yes | 1.069 | 0.534 | 0 | 1.246 | 0.831 | 0.0490 | yes | 0.0 | 0.00 | 0.00 | 0.15 | 0.00 | 0.15 | 0.3 | 0.00 | 0.00 | no |
| narrow-channel | yes | 1.315 | 0.657 | 0 | 1.498 | 0.998 | 0.0300 | yes | 0.0 | 0.00 | 0.01 | 1.42 | 0.01 | 1.41 | 14.0 | 0.00 | 0.00 | no |
| tiny | yes | 1.635 | 0.818 | 0 | 1.134 | 0.756 | 0.0200 | yes | 0.0 | 0.01 | 0.01 | 0.03 | 0.01 | 0.02 | 0.0 | 0.00 | 0.00 | yes |
| large | yes | 0.736 | 0.368 | 0 | 1.078 | 0.694 | 0.1207 | yes | 0.0 | 0.00 | 0.00 | 1.70 | 0.00 | 1.70 | 0.4 | 0.00 | 0.00 | no |
| slope | yes | 1.377 | 0.688 | 0 | 1.232 | 0.821 | 0.0509 | yes | 0.0 | 0.05 | 0.43 | 0.79 | 0.00 | 0.79 | 95.9 | 0.00 | 0.95 | yes |
| slope-hair | yes | 1.377 | 0.688 | 0 | 1.232 | 0.821 | 0.0509 | yes | 0.0 | 0.07 | 0.61 | 1.15 | 0.00 | 1.15 | 94.5 | 0.00 | 1.37 | no |
| dish | yes | 1.385 | 0.692 | 0 | 1.170 | 0.754 | 0.0404 | no | 0.0 | 0.48 | 0.66 | 4.50 | 0.50 | 4.00 | 54.1 | 0.00 | 9.72 | no |
| ops-3d | yes | 1.255 | 0.627 | 0 | 1.220 | 0.786 | 0.0418 | no | 338.2 | 0.48 | 0.50 | 12.50 | 0.46 | 12.03 | 23.2 | 100.51 | 8.88 | no |
| slotted | no | 2.286 | 1.143 | 48 | 1.649 | 1.117 | 0.0418 | yes | 0.0 | 0.48 | 0.50 | 3.00 | 0.48 | 2.50 | 0.0 | 0.00 | 3.00 | no |
| a user's bowl | yes | 1.071 | 0.536 | 0 | 1.187 | 0.747 | 0.1244 | no | 0.0 | 1.19 | 1.65 | 3.39 | 1.27 | 2.13 | 70.2 | 0.00 | 15.17 | no |

### The objective and where the time goes

| job | 4 efficiency % | at target % | ¼–¾ % | under ¼ % | air % | of it entries % | rapid % | full width %t | full depth %t | ½–full %t | ¼–½ %t | under ¼ %t | entries %t | links %t | full width %m | full depth %m | chip <½ % | ½–0.9 % | as asked % | over % | card s | fine s |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| rib-comb | 24.1 | 8.4 | 28.7 | 40.2 | 18.0 | 2.5 | 4.7 | 0.0 | 38.5 | 0.0 | 38.5 | 0.1 | 0.0 | 0.3 | 0.0 | 74.9 | 0.6 | 25.2 | 74.2 | 0.0 | 0.25 | 0.24 |
| fin | 42.9 | 0.9 | 76.0 | 0.8 | 16.0 | 4.4 | 6.4 | 0.0 | 51.8 | 25.7 | 0.0 | 0.1 | 0.0 | 0.1 | 0.0 | 79.8 | 1.1 | 95.4 | 3.5 | 0.0 | 0.57 | 0.34 |
| taper | 61.4 | 56.5 | 7.9 | 1.1 | 33.5 | 1.2 | 1.0 | 0.0 | 65.5 | 0.0 | 0.0 | 0.0 | 0.0 | 0.1 | 0.0 | 100.0 | 4.3 | 93.2 | 2.5 | 0.0 | 0.26 | 0.24 |
| free-ring | 81.6 | 71.6 | 4.1 | 8.8 | 14.9 | 1.1 | 0.6 | 0.0 | 76.0 | 0.0 | 0.0 | 0.0 | 5.7 | 2.7 | 0.0 | 99.8 | 0.2 | 68.1 | 31.7 | 0.0 | 0.08 | 0.08 |
| busy-level | 33.5 | 20.3 | 22.5 | 29.2 | 27.8 | 0.1 | 0.1 | 0.0 | 44.1 | 0.0 | 0.0 | 27.8 | 0.0 | 0.2 | 0.0 | 91.1 | 5.1 | 89.5 | 5.4 | 0.0 | 0.41 | 0.42 |
| light-pocket | 38.9 | 23.8 | 13.6 | 34.6 | 27.6 | 2.4 | 0.5 | 3.4 | 34.0 | 0.0 | 0.0 | 34.0 | 0.6 | 0.0 | 18.2 | 68.1 | 93.9 | 0.6 | 5.5 | 0.0 | 0.35 | 27.16 |
| light-outside | 111.0 | 90.4 | 0.0 | 1.6 | 7.5 | 0.4 | 0.5 | 0.0 | 90.4 | 0.0 | 0.0 | 0.0 | 0.0 | 1.5 | 0.0 | 99.9 | 99.9 | 0.1 | 0.0 | 0.0 | 0.12 | 8.25 |
| pocket-10 | 31.8 | 15.3 | 23.1 | 31.5 | 29.7 | 6.5 | 0.4 | 11.2 | 29.3 | 0.0 | 0.0 | 29.4 | 0.0 | 0.1 | 18.2 | 68.1 | 4.0 | 80.2 | 15.8 | 0.0 | 0.57 | 0.51 |
| pocket-40 | 19.1 | 10.4 | 8.4 | 47.7 | 32.8 | 15.6 | 0.8 | 26.9 | 19.8 | 0.0 | 0.0 | 19.8 | 0.0 | 0.0 | 18.2 | 68.2 | 4.7 | 10.1 | 85.3 | 0.0 | 0.31 | 0.31 |
| full-pocket | 10.3 | 6.1 | 3.9 | 50.4 | 36.8 | 23.2 | 2.7 | 46.3 | 6.9 | 0.0 | 0.0 | 6.9 | 0.0 | 0.4 | 66.4 | 28.0 | 3.0 | 5.2 | 91.8 | 0.0 | 0.35 | 0.38 |
| cavity-left | - | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.01 | 0.01 |
| full-sheet | 44.6 | 21.2 | 0.0 | 8.4 | 42.6 | 5.4 | 27.7 | 8.4 | 13.8 | 0.0 | 0.0 | 7.5 | 0.0 | 0.0 | 3.2 | 65.5 | 0.0 | 46.9 | 53.1 | 0.0 | 1.76 | 2.44 |
| gentle-circle | 47.0 | 49.3 | 0.4 | 9.1 | 41.1 | 1.5 | 0.1 | 7.7 | 49.8 | 0.0 | 0.0 | 0.6 | 0.0 | 0.7 | 2.9 | 97.0 | 2.4 | 83.5 | 14.1 | 0.0 | 0.71 | 0.60 |
| chorded-rounded | 27.3 | 18.8 | 11.2 | 36.0 | 32.7 | 5.6 | 1.4 | 8.4 | 32.4 | 0.0 | 0.0 | 22.9 | 0.0 | 2.3 | 6.4 | 80.7 | 8.6 | 78.0 | 13.4 | 0.0 | 0.78 | 0.80 |
| narrow-channel | 28.6 | 13.2 | 42.4 | 13.2 | 29.8 | 17.3 | 1.3 | 49.4 | 19.2 | 0.0 | 0.0 | 0.1 | 0.1 | 0.1 | 53.1 | 46.8 | 6.2 | 13.4 | 80.4 | 0.0 | 0.55 | 0.52 |
| tiny | 50.2 | 44.6 | 21.7 | 9.0 | 21.4 | 6.1 | 3.3 | 0.0 | 74.3 | 0.0 | 0.0 | 0.0 | 0.0 | 1.0 | 0.0 | 100.0 | 15.7 | 80.1 | 4.2 | 0.0 | 0.03 | 0.04 |
| large | 38.2 | 0.0 | 75.0 | 3.0 | 21.9 | 0.7 | 0.1 | 1.1 | 38.2 | 38.2 | 0.0 | 0.3 | 0.0 | 0.0 | 0.5 | 66.3 | 0.9 | 2.8 | 96.3 | 0.0 | 0.75 | 3.54 |
| slope | 71.6 | 56.5 | 24.5 | 11.0 | 7.6 | 0.3 | 0.4 | 0.0 | 59.5 | 19.7 | 6.4 | 5.5 | 0.0 | 0.9 | 0.0 | 82.5 | 2.8 | 95.6 | 1.6 | 0.0 | 0.29 | 0.32 |
| slope-hair | 68.6 | 58.4 | 15.5 | 18.8 | 7.0 | 0.3 | 0.4 | 0.0 | 57.4 | 19.7 | 10.3 | 4.5 | 0.0 | 0.8 | 0.0 | 83.1 | 17.1 | 81.4 | 1.5 | 0.0 | 0.29 | 0.28 |
| dish | 54.8 | 48.0 | 13.1 | 18.4 | 18.7 | 6.5 | 1.7 | 14.4 | 58.4 | 5.8 | 0.0 | 0.0 | 0.0 | 0.9 | 4.4 | 89.9 | 3.9 | 10.1 | 86.0 | 0.0 | 0.68 | 0.68 |
| ops-3d | 46.1 | 41.8 | 10.7 | 28.8 | 16.5 | 5.7 | 2.2 | 10.9 | 66.7 | 3.0 | 0.0 | 0.3 | 0.0 | 0.4 | 3.3 | 94.3 | 5.9 | 22.9 | 71.1 | 0.0 | 1.12 | 1.10 |
| slotted | 83.7 | 51.5 | 27.7 | 4.4 | 14.7 | 6.1 | 1.7 | 36.7 | 41.4 | 4.8 | 0.0 | 0.1 | 0.2 | 0.2 | 54.6 | 42.9 | 2.4 | 47.5 | 50.1 | 0.0 | 0.70 | 0.70 |
| a user's bowl | 49.5 | 39.5 | 27.2 | 24.7 | 6.9 | 2.1 | 1.6 | 34.1 | 40.0 | 8.2 | 8.9 | 0.2 | 0.1 | 0.0 | 41.4 | 52.4 | 6.0 | 26.8 | 67.2 | 0.0 | 0.87 | 0.92 |

### What it shows

- **Over the limit where entries and slots take more than the load asks.**
  The light pocket's largest bite is 14.9 times its target's cross-section
  (0.15 mm by 6 mm): its helixes go down full width, and at a fortieth of
  the tool any lap is many times the load's section; 15 bites are over the
  limit. The held slotted job's slot laps take 2.3 times its target (48
  bites), the free ring's 2.3 (8), the gentle circle's 2.3 (4). By decision
  0064 a new operation's lap is the preset's depth, so its section is the
  target's; these jobs and parts were made before it, or have no preset.
- **The light outside cuts more than it asks, by half the tolerance.** Its
  efficiency is 111%. Traced from its moves on the raster its load asks
  (0.0183 mm), its straight passes, 2,740 mm of them, take 0.175 mm a pass
  where the load is 0.15: the load and half the job's 0.05 mm tolerance (a
  named fault, below). Run again at a tolerance of 0.01 mm, they take 0.156 mm (the
  load and its 0.005 mm sliver) and the efficiency falls to 98.6%. Round
  material that is convex to the tool (1,280 mm) they take 0.200 mm, and
  round concave material (77 mm) 0.113: the width a held arc gives follows
  the material's curvature, as reasoned, but it is the smaller part. At a
  quarter of the tool the sliver is 1.7% of the load; at a fortieth, 17%.
- **A fault, named, not mended here: what a pass has swept is taken out of
  the material grown by half the tolerance, straight edges too.** When a
  pass's trail is taken out of the material the steering reads
  (Clearing::flush, crates/camcraft-core/src/strategy/adaptive/clearing.rs,
  line 1631: Region::around_polylines(&lines, self.p.radius, self.p.swept_arc)),
  the swept region is grown by its arc tolerance on top of the radius
  (Region::around_polylines, crates/camcraft-geom/src/contour/clip.rs,
  line 138: inflate(.., radius + tol, tol), so that its round ends, drawn
  as chords, contain the true circle). swept_arc is half the job's
  tolerance (SWEPT_ARC_TOLERANCES, strategy/adaptive.rs, line 1782). The
  padding is applied to the whole outline, the straight sides of the band
  as well as its rounded ends, so the material the next pass steers against
  stands 0.025 mm further off than the simulated material does: it is the
  remaining material shrunk, not the room grown, nor an allowance of the
  engagement's own (which reads the pass's own trail at the bare radius).
  The next pass holds its arc to the load against that edge, and so takes
  the load and half the tolerance: 0.175 mm at a load of 0.15. Without the
  padding on the straight sides it would take the load, 0.150 mm, on a
  straight pass; round a pass's rounded end the chords would then fall
  inside the true circle by up to the arc tolerance and the material read
  would stand nearer by that much, so the fix is padding that follows the
  chords, not none.- **The light outside's 23 bites over the limit are pass starts**, not that
  effect: 21 are the first 0.18 mm of a pass along the last ring round the
  boss, the tool 3.04 mm from its walls (2.1 to 2.5 times the target's
  section, each turning under 5°), and 2 are a pass's first moves turning
  45° and 70° round the stock's outer corner at X−21 Y−18.9 (2.9 and 3.5
  times). Its arc stays within 1.01 of the limit's there because the arc is
  read on the side, and a pass starting into the material takes it ahead.
- **The arc in an inside corner is real** (above): the light pocket's move
  into its corner takes 98.3° by geometry, 5.4 times the target, and the
  reading's 4.25 times on the raster its load asks is short of it.- **The time goes to air and to light cutting.** Efficiency runs from 10%
  (the pocket at a full slot, 37% of its time in air, most of it down its
  helixes) to 84% (the held slotted job); most parts lie between 25% and
  60%. Air at the feed is 7% to 43% of the time; under a quarter of the
  target, up to 50%. The busy level, the light pocket and the 10% pocket
  spend 28% to 34% of their time at under a quarter of the slab's depth,
  the floors below their slab's level.
- **The skin square to the part is what was asked, and read as a height it
  is not.** The held dish and 3D part and a user's bowl leave 0.48 to 1.19
  mm at least, against a median asked of 0.50, 0.46 and 1.27 mm (a cell under
  it, as the simulator rounds). The bowl's median is 1.65 mm, its most 3.39
  mm and its most past what was asked 2.13 mm, 70% of it past by more than
  the tolerance and a cell: the steps its 5.715 mm slabs and fine levels
  leave; as a height its most reads 15.17 mm. The slopes' are past by up to
  0.79 and 1.15 mm, their steps. The pockets' most, 1.3 to 1.4 mm, is the
  inside corners a 6 mm tool cannot reach. Past the reach: the held 3D
  part's 100.5 mm² is the area with no room it is told of (CC248's 75.2
  mm²), its most past what was asked 12.0 mm there.
- **The held slotted job's 45.1 mm² past the reach**, read by the first form
  of the skin, was the foot of its pocket's wall, from the floor at Z4 to
  the stock left on it at Z4.5, followed out level through the floor's own
  0.5 mm of stock across the pocket. Measured against the envelope, that foot
  is inside what was asked as far as it is in the material, and the job
  reads nothing past the reach and 0.0% past what was asked.
- **What the envelope moved, against the form before it** (which judged
  each point's thickness against a blend of the radial and axial stock by
  its normal's upward share, and the share over against the tolerance and a
  half cell): the share over fell on every part, most by a point or two and
  the light outside from 16.1% to 8.4%, the full sheet from 2.1% to 0.0%,
  the slopes from 99.8% and 100% to 95.9% and 94.5%, the dish from 56.2% to
  54.1%, a user's bowl from 79.0% to 70.2%: chiefly the margin, a cell where
  it was half one, as what is there and what was asked are now two crossings
  each known to half a cell; on these jobs the radial and axial stock are
  equal, so the envelope asks what the blend did but at the floors' and walls'
  meeting. The least, median and most there are unchanged. Working the
  scorecard out now takes 0.01 to 1.76 s where it took up to 0.86, the
  envelope being built over the ground each operation worked.- **Chips.** At the feeds asked a side cut takes sin φ of the chip asked:
  under half at the light loads (94% and 100% of the time), half to nine
  tenths at a quarter, about as asked where the cut is full width. None is
  over, as no feed is raised.
- **What it costs a run**: 0.01 to 0.41 s on ten threads (the full sheet's,
  unpacking its 64 million cells twice), against runs of 0.1 to 118 s. The
  reading again on the finer raster costs up to 9.9 s (the light pocket,
  whose run is 12 s): that is why a run does not do it.

### A proposal for the reading's arc at a corner (not built)

The reading misses part of a corner's arc by a share that does not shrink
with the cell, for two reasons that each scale with it: it reads a move at
the middle of half-cell steps, so its last sample is a quarter of a cell
short of the corner; and it reads the side at the cell nearest a point half
a cell's diagonal past the rim, and counts that cell only where the path
after brings the tool's axis within its radius of the cell's centre, so the
wedge just ahead of a corner, which the next instant takes, is counted only
where a later place comes 0.7 of a cell nearer than it must. Both offsets
are a share of the cell, so the share of the wedge missed is the same at
every cell. The change that would remove it: read a sample at each move's
end as well as its steps' middles, and ask whether the path after reaches
the place on the rim itself (within the radius of the rim point, as the
geometry here asks) rather than the centre of the cell beyond it, the cell
still saying whether material stands there. Cost: one more sample a move,
about 5% more samples on a pass of long steps and up to half again on a
light load's short ones, and the same count of onward tests, each a
distance to a segment as now. What reads that arc and would move:
the scorecard's arc and full-width share (so its slot time), CC239 (deep
full-width cuts, through the full-width depth), the app's Analyze tab and
playback readout (the arc and chip series), compare, and the tests that
hold readings: load::tests (the textbook chip and arc, the slots' laps),

un::tests_slotted (CC239 on the held slotted job), the app's readout
tests, and this record's corner test, whose bound would tighten. No posted
program reads it.

### A user's bowl against the independent simulator

An independent height-map simulator, written apart from camcraft, put this
bowl's roughing (on main at f1fdce4) at 49% efficient at the feeds asked,
40% of its time at the target, 27% under a quarter of it, 6.5% in air, and
its slots at about 30% of the time (29.5%) and 39.9% of the material. The
scorecard, on 0f2dd79: 49.5% efficient, 39.5% at the target, 24.7% under a
quarter, 6.9% in air, full width 34.1% of the time and 41.4% of the
material; its side cuts at the slab's full depth 40.0% of the time (the
simulator's 40.8%). Near, but for the slots' time, 4.6 points more. Not
settled which is wrong: the paths are not the same (stages 3 to 6 of
decision 0066 moved the bowl's: its fine levels evenly, its slots' ramps
from the end nearest the tool, 710 mm crossed where 902), and the two count
a move differently: the scorecard counts the whole of a move that was ever
full width, the simulator a move whose cut was 95% of the bit wide at its
widest. Its time under a quarter is 2.3 points less, which may be stage 3's,
which took the fine level that fell 0.95 mm under the slab above; not
checked.
