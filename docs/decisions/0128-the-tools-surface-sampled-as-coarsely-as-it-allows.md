# 0128 — The tool's surface, sampled as coarsely as it allows

**Status:** decided by the owner, 2026-12-20, as part of the plan to make
generation faster ("implement entire plan"); tried first on a branch and
accepted from its pictures and times; built on branch `spiral-field`. The 3D
Spiral's programs change. · **Milestone:** unreleased

## Question

The 3D Spiral on the 380 mm bowl took over ten minutes to work out
([decision 0126](0126-a-run-times-its-stages.md)): 108 s building the
surface of places the tool's tip can be, and 578 s solving one blend over
its 4.6 million vertices and choosing the turns on it. The surface was
sampled the same everywhere, a third of a stepover apart, whatever the part
did there, and most of a part is smooth. How coarse may the sampling be, and
what may then be missed?

## Decision

1. **The lattice stays as the address of every place, and is asked only
   where the surface needs it.** The lattice of
   [decision 0050](0050-the-tool-surface-from-exact-crossings.md) is kept,
   a third of a stepover apart, and its cells are gathered into squares,
   each twice the last across (`camcraft_core::strategy::sparse`). A square
   is kept whole where the nine nodes of its corners, the middles of its
   sides and its centre say the surface in it is one smooth piece, and is
   cut into four where they do not, down to the lattice's own cells, which
   are what the lattice had everywhere before. The largest square's nodes
   are no further apart than half the tool's radius, the bound the
   lattice's own pitch has always had. Neighbours are kept within one step
   of each other. So along an edge, a bend, a foot or a curved boundary the
   surface is sampled as it was, and a floor or a straight wall is a few
   large triangles.
2. **The rule is a fixed rule of the part, the tool, the area and the
   error**, the error a twentieth of the stepover. A square is kept whole
   as one of two kinds. *Plain*, meshed from drop to drop: the tool rests
   on the part at all nine nodes, held the same way; each middle drop is
   within the error, measured square to the surface, of the mean of the
   corners either side of it; and the ground between is gentle (no steeper
   than 0.7), or, where it is steeper, the tool moved level along the sides
   of its eight triangles finds nothing standing in it. *A wall*, cut at
   the levels as the lattice's own cells are: every level move along those
   sides goes into the part, held as the nodes are, in one straight line
   at each level seen from above; its feet are at their nodes or in line;
   and the drops between are within the error of the line between their
   neighbours. Either kind may lie across the area's edge where that runs
   straight across it, to the error. Every drop and level move is exact and
   depends only on its place, and the squares are judged from the largest
   down, each by itself: the same squares on any number of threads. The
   module's own page gives the rule in full.
3. **What a square kept whole changes of decision 0050.** That decision
   sampled every lattice node at its drop and every lattice edge at every
   level, and made every lattice triangle between two levels a prism. A
   plain square is now meshed with no level cut across it, so the surface
   there has no vertex at a level, and a wall square is cut at the levels
   only along the sides of its eight triangles, whose places along a level
   are as far apart as the wall's bend along that level allows, by the same
   error. Where a square is the lattice's own cells nothing changes. The
   joins are still decided by the drops alone, a polygon's corners on a
   side two triangles share are the same for both, and every edge inside
   the mesh is still two triangles'. A square's eight triangles take in the
   middle node of each half of a side where a finer neighbour lies across
   it; beside a square of the least level a half has two lattice cells
   across, one of which can have a triangle and the other none, as at the
   area's edge, and the node is taken in wherever either has one. The level moves made judging a wall
   are kept and the build asks only those it does not find.
4. **What the lattice can miss, and why no cut point depends on it.** A
   square is judged by nine drops, so a thing standing in it is found only
   where it lifts the tool at one of them. The tool cannot go into anything
   narrower than itself, and anything as high as its radius lifts it over
   its whole width, four nodes of the largest square. A low thing lifts a
   ball of radius `R` only within `sqrt(2 R h)` of it, `h` its height: with
   nodes `d` apart a point lower than `d² / 4R`, or a ridge lower than
   `d² / 8R`, can pass between the nodes unseen: at `d = R / 2`, a
   sixteenth and a thirty-second of the radius. What is missed moves where
   the field puts the path, by about the missed height. It moves no point
   of the path off the part: every point cut is laid again by an exact
   drop, or an exact level move on a wall, and every move passes the exact
   check, as before. A test holds it: a ridge 0.07 mm high between two
   columns of nodes is not seen, the same ridge along a column is, and over
   the unseen one every point of the spiral is the exact drop at its place.
5. **The memory bound counts the drops, not the lattice's nodes.** The
   budget of nodes (a scallop's, 3D spiral's or grain finish's) was held
   against the lattice's node count, and the lattice made coarser until it
   fitted, with CC210. Sampled coarsely, memory follows the drops made, so
   the budget is now held against those: the lattice is made coarser only
   where the surface needs more drops than the budget, found before the
   round that would pass it is asked. The lattice's own nodes cost an
   address each, a height and a few flags, and may be four times the
   budget. The report's node count is the drops. CC210's words stand.
6. **Round a spiral's middle the band is cut finer, not the lattice.**
   Round the peak of a floor's blend the turns are small ovals, and a line
   drawn straight across a large triangle is a chord of one. That is a need
   of the field's, not of the surface's, which is known across those
   triangles as well as anywhere. So nothing is asked of the part again:
   the band's triangles round the peak are cut where they lie, a side while
   `l² > 8 · error · (r − unsure)`, `r` how far it is from the peak and
   `unsure` how well the peak is known, and the blend is solved again over
   what was cut, held on its rim (`spiral_blend::finer`). The middle cannot
   be known before the lattice by a rule of the boundary alone: it is the
   peak of the blend, which depends on the whole of the ground. A first
   coarse lattice to find it, then a second, was the trial's stand-in and
   did the surface's work twice; cutting the band does none of it again.
7. **The blend is solved with a multigrid cycle.** Conjugate gradients
   preconditioned by the incomplete factor took a number of steps that grew
   with the mesh's width in triangles, 498 s on the bowl. Preconditioned by
   one cycle of multigrid by smoothed aggregation, made from the matrix
   alone (`spiral_blend::multigrid`), the number hardly grows. It is used
   from 4,096 unknowns; below, the factor as before.
   The aggregates and the sweeps are made on one thread in the order of
   the unknowns, and what is shared among threads is row by row, each
   row's sum in its own order: the same values on any number of threads.
   Tests hold the two solvers to the same answer on small and large
   systems.
8. **The turns are found from the blend's slope in one sweep**, which
   changes [decision 0051](0051-one-spiral-that-follows-the-edges.md). That
   decision chose each step between two turns by estimating it, drawing the
   line, measuring it against the last and closing in; and, where the
   spiral as drawn was wider than the stepover, held the step to blame to
   less and chose the turns again from there. Now the count of turns is one
   function of the blend, `dc/du = 1 / (stepover · g(u))`, `g(u)` the least
   slope on the triangles the line at `u` crosses, found exactly by one
   sweep through the triangles (`spiral_blend::slope`), a whole number of
   turns to a band. No two lines a turn apart are then farther apart than
   the stepover, to first order. The spiral as drawn is still measured
   against itself a revolution back, and where that finds it too wide the
   count is made steeper there and the spiral drawn again, in eight rounds
   at the most, as before. What the steeper steps add is taken from the
   steps of the same band the spiral was measured nearer itself across,
   each by the same share of what it has to spare and none past the
   stepover: a band's count is whole turns, so a round adds a turn only to
   a band with no such room.
   The last measurement is made on the spiral as it is laid on the part,
   not only as it is drawn. Each laid point is measured against the laid
   line a revolution back, and counts where it and the point it is measured
   to both lie within a twentieth of the stepover of the drawn line; the
   drawn line's own widest gap is asked beside them. Where the greater of
   the two is more than a hundredth over the stepover, the count is made
   steeper there and the spiral drawn and laid again, within the same eight
   rounds. A round is kept only if it lowers that measure: the first that
   does not is thrown away and ends them, the count put back as it was and
   the spiral drawn and laid from it once more. A round that asks more
   turns than a band may have (20,000) cannot be drawn, and ends them with
   the spiral it was asked of: a job is not refused for a round that only
   the laid spiral asked for. Points that laying takes
   farther off the drawn line are left out of what the count is fitted to,
   as more turns do not bring them back, but not out of the warning: CC228
   is raised from the widest gap over all the laid points, and says whether
   a smaller stepover would lessen it.
   The search for the
   steps is gone, with its bound and the note that it was reached: **CC234
   is no longer raised.** The report's widest gap between two turns and its
   count of bounded steps are gone with it; the widest gap of the spiral
   from itself, which CC228 is raised from, stays.
9. **The count is fitted both ways to what is measured.** The slope's
   count is a bound: the least slope along a line is the least of its
   triangles', each known only as well as its triangle is shaped, and the
   least of many is lower than the true one. Left at that, the dish's
   spiral had two revolutions more than the search gave it and the ops-3d
   part's four more, 1.6% and 3.6% more length fed. So the measurement that
   is made anyway is used the other way too, before anything is made
   steeper: a step between two turns that every point of the spiral across
   it is nearer than the stepover over is made gentler by the most they
   measure, where that saves its band a whole turn, twice at the most
   (`spiral_blend::fitted`). After the first round made steeper, the count
   is only made steeper.
10. **A floor's last turn is looked for by its depth below the blend's
   top.** The last turn round a peak is the lowest level every vertex above
   is within half a stepover of. Round its peak the blend falls away as the
   square of the distance, so on a floor a thousand stepovers wide that
   level is a part in a million of the top below it, and halving the level
   itself to a part in a million found none: the 380 mm bowl at a 0.3 mm
   stepover was refused once its lattice was no longer made coarser. The
   depth below the top is now halved as a power of two, to a hundredth of
   itself, in thirteen lines drawn whatever the floor's width.
11. **The ground is cut once for the flats and the rest.** Where a ground
   has no flat and no strip, the rest is the ground as it is cut already,
   and is not cut again; where it has, the two are cut at once.
12. **The new stages are timed** on the run's timers
   ([decision 0126](0126-a-run-times-its-stages.md)), whose own names stay:
   within `ground/drops` the lattice's rounds `squares`, `even` and
   `cells`, and metered its drops at nodes (`node`), its level moves
   judging walls (`move`) and its drops between nodes (`between`);
   `ground/area`, the surface's vertices asked of the area; within `solve`
   the blend's `delaunay` and `system`, the finer cut (`finer`, with the
   same two) and the peaks counted (`peaks`); and `draw/fit`, the count
   fitted, in place of `draw/tighten`.
13. **The same work is then done with less, and no answer changes.** Items 14
   to 19 were built after the rest under one rule: they move no program, not
   by a bit. An idea that would have moved one was left out (see *Not
   solved*). Each is held by a test to the code it took the place of, or to
   the plain way of asking, to the last bit, and what is shared among
   threads at 1, 8 and 12 of them.
14. **A drop looks only at the triangles that could hold the tool higher.**
   A triangle's box says the most it could hold the tool at. A drop asks a
   triangle only where that is as high as the one that holds it so far, and
   starts with the one that held it last, mostly the same again. What one
   triangle says rules out others only if it is one the drop itself looks at,
   by the very test that chooses them. The first build took the last one at
   its word wherever the tool had gone since: a rounding out of reach of a
   wall it could still say the wall held the tool, and so hide the floor, and
   the tool came down lower than it should or found nothing. A level
   move asks only the triangles the tool could go into at its height. A ball
   dropped on one triangle over and over, as when closing in on where it
   goes in, works out once what of the triangle does not change from place
   to place.
15. **Where a ball goes into a triangle is halved mostly without drops.**
   Closing in on that place asks at each halving whether the tool is in. A
   convex tool's height over one triangle is concave along a straight move:
   between two places it is above the line through them, and beyond them
   below it. So two drops tell the answer over most of the move, and only
   those where the line passes within a billionth of a millimetre of the
   height asked, or says nothing, are dropped at. The place told and both the
   line is drawn through must be well within the ball's reach of the triangle,
   seen from above. Surely out of reach nothing is found. At the edge of the
   reach a drop finds the triangle or not by rounding, so every place there is
   dropped at, and a drop that found nothing never says anything of another
   place. How far off a drop as worked out can be is derived from its own
   arithmetic, and grows with how steep the triangle is; one it could be off by
   a quarter of a billionth of a millimetre on is dropped onto at every place.
   Only a ball is told so: a drop takes a point a billionth of the triangle's
   size outside it for one on it, which lifts a ball by the square of that and
   a sharp tip or rim by that times a slope, more than the line can be trusted
   to. A cone could come out too low over one triangle alone, where an edge
   steeper than its flank ran out from under its rim and a rounding put the
   place it touches outside its reach. That is mended, and moves no held
   program, as on a closed part the next triangle held the cone at the same
   height.
16. **Moves nothing looks at between cut the stock together.** After an
   operation is linked its moves cut the stock one after another, and most
   are not looked at until many more are cut. They now wait and are cut at
   once, a band of the stock's rows to a thread, each row by its moves in
   their order, so each row is what it was. While moves wait the sweep holds
   the stock, so nothing can read it before they are cut. The shank is asked
   of the stock without them first, which only stands higher: clear of that,
   it is clear.
17. **The spiral as drawn is smoothed in stretches, one to a thread**, each
   with as many points beside it as there are passes, which is as far as the
   passes can carry anything.
18. **Tables are sorted, not hashed.** The edges of a band's mesh are found by
   the vertex they start from (`camcraft_geom::halves`), and the pieces of
   the spiral near a point a revolution back in a sorted table of the cells
   they reach. The table is counted before it is filled: filled as it grew,
   measuring the bowl's spiral took 239 MB more for a moment, and now takes
   100, as it did with the map before it. The blend's weights and the order
   its triangles are crossed in are worked out over threads.
19. **A vertex of the surface asks only what is near it.** Whether it is in
   the area is asked of the edges in its own row, by the index
   (`contour::Indexed`) other operations already use. That index called a
   place outside if it lay a rounding under the topmost edge and came out in
   a row past the last; it is now asked in the last. Which earlier vertex it
   is one with is looked for in its own cell, and in one beside it only where
   it lies within the rounding of that side, not in all 27.

## What was found on the way

- **A crease across a square kept plain.** Where two gentle slopes meet in
  a line across a plain square, the surface is off the square's triangles
  by up to twice what the middles show. At a dome's foot on the ops-3d part
  that was 0.2 mm at an error of 0.05 mm, on ground steep enough to be laid
  by its height, and the spiral stepped back there. So a steep square is
  plain only where the level moves find no foot in it, and a square that is
  not flat while its four quarters are is cut, a bend its quarters follow.
- **Where the field puts a point is known only to the error.** Where a turn
  goes round a corner on a crease, two of its points nearer each other than
  that can be laid in the other order: a step back of a few hundredths of a
  millimetre, which the run warns of (CC231). On the ops-3d part at six
  stepovers from 0.94 to 1.10 mm it happened at two of the six, against
  one of six on the lattice sampled everywhere; with the steep kind of
  plain square off, or held to a quarter of the error, at three of five,
  with a fifth more vertices on the bowl. It was left as it is.
- **A mesh split along half a side.** A square of the least level took in
  the middle node of a half side only where the first lattice cell across
  that half was finer and had a triangle. At the area's edge the first can
  have none while the second has one, which has the node as a corner: the
  mesh was then split along that half, two crossings of the edge found at
  one place 0.00004 mm apart, and the ground's border ran in to the node and
  out again. On the held Grain finish the steep ring's top turn followed it,
  a point 0.1 mm in at X-0.352 Y16.968 (CC227); the outer ring had another,
  0.05 mm, at X6.891 Y-15.275. Every cell across the half is asked now; the
  ground's borders of that job lie on the area's edge everywhere but at the
  Bottom, as before, and a test of round areas holds that no node lies
  inside another triangle's side.
- **A slot the ball only just fits.** On the held two-layouts job the
  finish's 4 mm ball runs over the plate's 4 mm slot, and reaches the
  slot's floor, 3 mm down, only on a line down its middle and in a small
  area at its corner. Every pass that reaches the floor goes down a step
  taller than the 0.5 mm a pass may cut down, and is broken there. Round
  the corner the lattice is main's: its own cells, at the same places, with
  the same drops; the blend's values there are within 0.021 of main's, in a
  range of 74 across the corner. The turns lie up to half a turn to one
  side of main's because the count is the slope's, fitted (items 8 and 9), not
  because the blend differs. The spiral as drawn crosses the corner smoothly
  on both. Laid on the exact surface, which is main's code unchanged, a pass
  runs out sideways and doubles straight back, or dives to the floor at a
  point and climbs straight out, wherever a turn happens to cross the floor:
  in a window round the corner main's program turns back by more than 120°
  in 7 places and this branch's in 3. How many passes reach the floor, and
  so how often the spiral is broken, follows where the turns happen to
  cross. At stepovers of 0.79, 0.795, 0.8, 0.805 and 0.81 mm, main breaks
  its passes 10, 6, 5, 12 and 13 times (CC204; its pieces, CC230, 11, 7,
  6, 13 and 14) and this branch 7, 8, 10, 9 and 7 (pieces 8, 8, 10, 9 and
  7). At the job's own 0.8 mm main is at its fewest. In the pictures every
  turn that crosses the slot's long edge steps down about half a millimetre
  there, and in each program one turn just passes the 0.5 mm limit and is
  broken, a different turn in each. At the tip of the V-shaped pocket this
  branch's laid line runs out sideways, comes back and drops straight down
  0.85 mm, where main's slopes down 0.62 mm in the same place. Not changed
  here:
  laying that wanders off the drawn line over a floor narrower than its own
  steps is a fault of main's too, in TODO.md.
- **More than one knot of the count a turn** followed the slope more
  closely and turned the spiral back on itself on the ops-3d part, which
  broke it into up to four pieces. One knot a turn, the whole turns alone,
  is kept.

## The numbers

The bench set of [decision 0126](0126-a-run-times-its-stages.md), release
build, 12 threads, on the PC that decision's figures were taken on. The
times move with what else the PC is doing: on 2026-12-21 another session's
build ran beside them, and main's run below took 960 s where decision 0126
measured 760 s.

| bowl-spiral (380 mm bowl, 6 mm ball, 0.6 mm stepover) | Whole run | Peak memory | The 3D Spiral |
|---|---:|---:|---:|
| Before (decision 0126) | 760.0 s | 1,951 MB | 754.8 s |
| This branch before the count was fitted, a quiet PC | 29.4 s | 1,387 MB | 26.0 s |
| This branch, the bench set, 2026-12-21 | 36.5 s | 1,405 MB | 33.1 s |
| Main and this branch one after the other, the same hour, 12 threads | 960.1 s and 43.5 s | 4,117 MB and 1,349 MB | about 954 s and 36.6 s |

(Main's build gives no time for an operation of its own; its spiral ran
from the model read to the spiral's report, 954 s of its 960 s.)

Where the bench's 33.1 s went, each a wall time: the ground 10.7 s (the
lattice's rounds 6.4 s, whose level moves judging walls are 55 s of
threads' time in 635,916 moves, its drops at nodes 5.4 s in 324,411 and
between nodes 5.4 s in 15,937; the surface 2.8 s; the area 0.6 s; the cut
0.7 s), the flats 0.9 s, the chains 1.4 s, the solve 6.6 s on one thread
(the blend 4.6 s, of it the Delaunay flips 1.5 s and the system 3.1 s; the
turns 1.7 s; the peaks 0.3 s), three drawings of the spiral 4.8 s, laying
1.9 s, linking and cutting into the stock 6.0 s. The dish's 3D Spiral took
3.9 s in the same set. On 1, 8 and 12 threads the dish's and the ops-3d
job's programs are the same byte for byte, and the bowl's on 4 and 12.

Those times were taken before the count was fitted to the spiral as laid.
That costs the bowl one more round, drawn, laid and measured, 3.7 and 4.7 s
in two runs beside other work; its peak memory was 1,376 MB.

What the programs show against main's, the spiral as laid measured a
revolution back over all its points, and how many of them are more than a
hundredth over the stepover:

| Job (stepover) | Main: widest, points over, fed | Count fitted to the drawn spiral | This branch: fitted to the laid spiral |
|---|---:|---:|---:|
| bowl (0.6 mm) | 0.603 mm, 0, 231,886 mm | 0.614 mm, 1,710, 231,597 mm | 0.600 mm, 0, 232,497 mm (+0.26%) |
| dish (0.8 mm) | 0.809 mm, not counted, 4,768 mm | 0.794 mm, 0, 4,799 mm | the same program (+0.66%) |
| Grain finish (0.8 mm) | 0.805 mm, 0, 5,320 mm | 0.791 mm, 0, 5,304 mm | the same program (-0.31%) |
| two-layouts, the plate (0.8 mm) | 1.556 mm, 37, 21,035 mm | 1.472 mm, 49, 21,107 mm | the same program (+0.34%) |
| ops-3d (1.0 mm) | 1.178 mm, 59, 10,461 mm | 1.060 mm, 55, 10,544 mm | 1.067 mm, 6, 10,563 mm (+0.97%) |

Fitted to the drawn spiral alone, the bowl's was up to 0.014 mm too wide
between 150 and 190 mm from the middle: laying moves the points of those
turns up to 0.011 mm off the drawn line. One round on the laid spiral
closes it. The ops-3d spiral takes three, each lower than the last (1.038,
1.021, 1.015, then 1.0002 mm where the points are held); the six points
still over are where laying leaves the drawn line. On the two-layouts plate
a further round makes the held gap wider, 0.915 mm against 0.829, so it is
thrown away. The two-layouts finish has fewer sharp turns than main's (223
against 251) and is broken more often (CC204 10 against 5, CC230 10 against
6; see the slot above). Nothing gouges in the bowl, the dish, ops-3d or
two-layouts.

CC228 is newly raised on ops-3d (1.067 mm at a 1.0 mm stepover) and on
two-layouts' plate (1.472 mm at 0.8 mm). Their spirals are not wider than
main's, whose own laid lines reach 1.178 and 1.556 mm: main measures only
the drawn line, and does not see it.

The count of
[`fitted`] is still a little over what the stepover asks: each step is
given the most any point within two turns of it measures.

The figures above were taken before items 13 to 19. With them, on the same
PC at 12 threads, the two builds run by turns seven times each, with one
small job of one thread running beside them (the mean, and the least and
the most):

| Job | Before items 13 to 19 | With them |
|---|---:|---:|
| bowl-spiral, the 3D Spiral alone | 25.0 s (24.3 to 25.8) | 13.7 s (13.5 to 14.0) |
| bowl-spiral, the whole run | 26.9 s (26.1 to 27.5) | 15.5 s (15.4 to 16.2) |

The table was taken before the fault told of below was mended. With the
mends the two builds were timed again by turns, four times each, three times
over, and each time other builds were running on the PC, so these are not
times to set beside the table's. In the least disturbed of the three the 3D
Spiral alone took 25.2 to 30.3 s before items 13 to 19 and 14.3 to 16.2 s
with them. In the other two one build's own times differed by more than the
two builds do, so they say nothing. It was not timed again on a quiet PC.

The most memory the run holds at once is where it was, 1,223 MB, in the solve,
counted in the bytes the program has asked for and not given back. What the
system reports is more, and differs by 100 MB and over between two runs of one
program, as the allocator keeps some of what is given back: in the seven runs
of the table it was 1,398 to 1,424 MB before and 1,428 to 1,490 MB with them.

## A fault found before this was built in

The first build of items 14 and 15 passed the held programs and was wrong. It
let what one triangle says rule out others by a looser test than the drop
itself uses, twice.

- **The drop.** The triangle that held the tool last was taken at its word
  wherever the tool had gone since. A few last places of a double out of reach
  of a wall it still said the wall held the tool, and the floor, lower, was not
  looked at. The drop then found nothing, or, where something lower had a box
  high enough to be looked at, came down on that: 13 mm under the floor in a
  case made up to show it.
- **The halvings.** A drop that found nothing was taken as proof that every
  place before it finds nothing. Of 23,169,600 level moves along walls the
  tool's radius off them, 679 went in at another place than they should, 350 of
  them later, by up to 24.8 mm along the move.

Items 14 and 15 state the rule each now keeps, and tests walk every tool along
walls and compare each answer with the plain way of asking, one drop after
another, as the fault turned on the drop before.

What would have caught it on a machine's program, and what would not:

- The check that refuses a program for cutting into the model (CC112) rests on
  the same drop and the same halvings, so it could have passed its own fault.
- The count of gouges in the run's *verified* line does not. It compares the
  stock as cut with the top of the part drawn straight from its triangles. It
  sees only to its grid, and beside a wall it allows its reach across.

## Not solved

- What is left of the time is mostly the lattice's squares, the solve's system
  and the laying. A coarser end to the halving of item 15, at a billionth of a
  millimetre, was tried and left out: it changed how many rounds of the
  spiral were kept on two-layouts' finish, and so its program (TODO.md).

- Where laying leaves the drawn line, as over a floor narrower than its own
  steps, the turns can still be farther apart than the stepover, and no
  count of turns mends it. The run warns of it (CC228).
- Why laying moves the bowl's turns most on the plain squares of its outer
  wall, up to 0.011 mm, is not measured; the count now allows for it.
- A ridge or a point lower than the bound above is not seen by the field,
  so the turns over it are where they would be on the plain surface, each
  point lifted onto it.
- A groove in a wall narrower than a wall square's side is long is not
  followed where the nodes and the drops between do not see it.
- Two copies of a part on a sheet can be cut with a turn's difference. A
  turn is saved only where the count as measured fits in one fewer whole
  turns (item 9), and what is measured moves by a few hundredths of a turn
  with where the nodes and the squares fall, which are laid from the corner
  of the whole area. On the held dish the floor asks 30.05 turns of one
  copy, which keeps 31, and 29.99 of the other, which gets 30: 52 and 51 in
  all, 0.794 and 0.808 mm wide at a stepover of 0.8. Alone, its lattice at
  16 places a quarter of a cell apart, it is cut in 52 turns at 11 and 51 at
  5. Sampling each piece of ground from its own corner would make copies
  alike, but the pieces are known only once the ground is sampled.
- The solve of one band is still one thread's work but for its products, its
  weights and the order its triangles are crossed in.
