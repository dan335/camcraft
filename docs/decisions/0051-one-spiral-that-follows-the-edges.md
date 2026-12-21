# 0051 — One spiral that follows the edges

**Status:** decided, 2026-11-24 · **Milestone:** 0.12

## Question

A user finishing a bowl, a floor, a wall up to a flat rim between two sharp
edges and a wall down the outside, asked for one continuous toolpath over
all of it: no link from ring to ring, lines that follow each edge where they
are near it and change shape gradually between, nothing left blank either
side of the rim, smooth ovals in the middle of the floor with no point or
corner, and the stepover a maximum rather than a constant. In the user's
words, the bit should not have to slow down or suddenly change direction.

What Scallop cut on that bowl was rings wrapped round a line down the middle
of the floor and linked one to the next, bands either side of the rim where
its zones meet, and three families of rings, outside, rim and inside, that
meet without blending.

Scallop cannot be bent into this. Its rings are lines a constant distance
from an edge, and such lines grow corners and, in the middle of a floor
longer than it is wide, a lens: that is what a distance is, not a fault in
how it is measured. A line a constant distance from one edge keeps that
edge's shape until it meets a ridge, so it cannot take on the shape of the
edge across the band from it. What was asked for are the properties of a
different kind of field.

## What was decided

**A new finish, the 3D spiral** (`"3d-spiral"`), beside Scallop, which stays
as it is. It is one continuous spiral over the surface of places the tool's
tip can be ([decision 0050](0050-the-tool-surface-from-exact-crossings.md)),
walls and the flank beside the part included, cut at the Bottom, with no
link between its turns.

**The edges it follows** are the surface's own: the edge of the area, where
the surface is cut at the Bottom, and the two borders of every flat that
lies between two bands where the tool rolls over a sharp edge, as a bowl's
flat rim between its two edges. The rolling bands are the ones Scallop
already finds ([decision 0039](0039-scallop-zones-at-a-sharp-rim.md)); the
surface is cut again at the flat's two borders and nowhere else, so it is a
chain of bands, each inside the next: on the bowl, the outside wall from
the Bottom over the outer rolling band to the flat, the flat, and the inner
rolling band, the inside wall and the floor. The rolling bands are crossed,
not followed.

**The blend in each band.** On a band shaped like a ring, the field that is
nought on its inner border and one on its outer and has no bump between,
the solution of Laplace's equation. Its level lines follow both borders and
change shape gradually from one to the other across the whole band, and on
a ring it has no peak, pit or saddle inside, so every level is one closed
loop. On the band at the middle, the floor, which has one border, the field
nought on the border with a uniform source, Poisson's equation: it has one
smooth peak, and near a smooth peak the level lines are ovals, not a lens
and not a point. Neither field has a corner anywhere. Each is counted on
the triangles its lines are drawn on: a ring's has no highest or lowest
point or saddle inside it, the floor's one highest, and anything else is a
false peak, and refused.

**The triangles are joined again first.** The surface has thin triangles
and triangles with wide angles, from its walls and its lattice, and on
those the usual way of solving these equations gives some neighbours a
negative weight, which makes false peaks. The cure is known: the same
vertices joined again along the surface, edge lengths only, every edge
between two triangles flipped where the two angles across it sum to more
than half a turn, until none does (an intrinsic Delaunay triangulation).
No vertex moves and the surface covered is the same; every weight is then
not negative, so the value at each vertex is a mean of its neighbours' and
no false peak can form. Triangles too thin to lay flat have their edges
lengthened by the least that makes them so first. The solve is conjugate
gradients, preconditioned by the system's incomplete factor, every sum
taken on one thread in a fixed order, so the same band gives the same
values on any number of threads.

**The stepover is a maximum, of the turns and then of the path as cut.**
From one turn to the next, the step in the field is the largest for which
no point of the new line is farther along the surface than the stepover
from the last: estimated from where the field rises most slowly along the
last turn, then measured and closed in on. So no two neighbouring turns are
farther apart than the stepover anywhere, and where a band is narrower they
are closer, by about the ratio of its narrowest width to its widest. The
path between two turns is a level between theirs, and where the step from
one turn to the next changes quickly, as at the foot of a steep wall, it
can be farther from itself a revolution before than either pair of turns.
So the spiral is measured too, every point against itself a revolution
back, and where it is wider than the stepover the step to blame is held to
less of it, the turns chosen again from there and the spiral drawn again,
until it is within a hundredth of the stepover, in eight rounds at the
most.

**One spiral.** The levels are relabelled to count turns, joined across the
chain at the borders the bands share. The count less the share of a
revolution round the floor's peak, seen from above, is a number whose
whole-number line is one curve that moves out one turn each revolution:
there is no hand-over from one turn to the next. Across a band's border
only the spacing changes, not the direction. It starts once round the last
oval about the peak and ends once round along the edge of the area at the
Bottom. From the middle out unless asked; from the outside in it is the
same path the other way, of the other direction, so it goes round an
inside wall as asked either way.

**Smoothed, and every point laid again.** The spiral, straight within each
triangle and turning where it crosses an edge, is smoothed within a
fiftieth of the stepover of where it lay. Each point is then laid on the
part again as a true tool position, as Scallop's ring points are: a drop on
gentle ground, a level move at its own height on a wall. Every move is
refined to the tolerance and kept out of the part by the exact check; where
the check refuses a move, the spiral is broken there and the linker joins
the pieces.

**Its direction** says how it goes round an inside wall, a wall round a
hollow: climbing unless asked. One spiral goes round one way, so it cuts
an outside wall, round a boss, the other way; both ways is refused.

**What it refuses**, saying where: a floor with more than one peak, which
wants a boundary for each; a blend with a false peak or a saddle; a band
that is neither a ring nor a disc, as one round two holes; a turn that is
not one closed loop; bands joined to one another that make no one chain; a
solve that does not settle in its bound, and turns that stop short of a
band's far border. Ground in separate pieces is not refused: each piece is a
spiral of its own (below, 2026-12-02); but one piece refused refuses the
whole operation, and nothing is cut in part. Faces to machine or avoid are
refused by the job.

**What it warns of**, in the run's warnings and the checks: a turn sharper
than 30° away from the peak (CC227, at the sharpest's move), where the
spiral crosses a sharp edge that is no flat between two rolling bands; a
spiral still wider than the stepover after its eight rounds (CC228); pieces
of the turns left off the spiral (CC229), and the spiral going back round its
middle (CC231), each at the move nearest the first and saying where that is
(the two were one code, CC229, until 2026-11-24); and the pieces the check of
its moves broke it into (CC230, a note). Each is worded once, for the run's
warnings and the checks alike (`SpiralFound::said`), and is of one spiral,
named "spiral k of n" where an operation cuts more than one. As notes, the
searches that stopped at their bound: the places where its grounds end
(CC233), the steps between its turns (CC234) and a band's flips to Delaunay
(CC235); and, as a warning, prisms of the surface left out (CC232).

**In the app** it is *3D spiral*, after Scallop. Its *Passes* has the
*Maximum stepover*, climb or conventional and middle out or outside in, and
its *Geometry* the boundary and no surfaces. `camcraft post --strategy
3d-spiral` posts one alone.

## What was measured

On a user's bowl, the one that asked for it, against today's Scallop of the
same job; on `ops_3d` and on a made-up dish, against nothing but camcraft's
own runs.

| | Scallop | 3D spiral |
|---|---|---|
| A user's bowl: passes, lifts, gouges, warnings | linked rings | one, none, none, none |
| A user's bowl: length fed | | 13% more |
| A user's bowl: widest gap between neighbouring turns, as posted | | 0.82% over the stepover |
| A user's bowl: predicted time, by one model of a controller | 6.1 min | 5.5 min |
| A user's bowl: places that model slows below half the feed | 388 | 49 |
| A user's bowl: time to work it out, ten threads | 35 s | 56 s |
| `ops_3d`: length fed | | 69% more |

The model is camcraft's own, of how the user's controller plans its feed
along a program; that controller's own rule is not published, so the two
times and counts are a model's, not a machine's. On the bowl the spiral is
longer because its turns close up where a band narrows and it fills the
strips where the tool rolls over the rim's edges, and quicker in the model
because it has no links and the model slows it in an eighth as many
places. On `ops_3d` it is longer still: the block's top round its pocket is 18 mm wide on one side and 4 on
the other, so its turns there close up more than four times over, and the
pocket's sharp corners, edges that are no flat between two rolling bands,
are crossed with a corner, said in CC227.

**Where the time goes**, on the bowl: building the surface, 29 s of 56;
cutting it into bands, 8 s; the solves and choosing the turns, 16 s; laying
the spiral on the part, 2 s. The solves took 50 s before they were
preconditioned and shared among threads.

## Tried and dropped

- **The far borders of the rolling bands as edges to follow**, so that each
  rolling band was a band of its own. Every turn in a rolling band touches
  the same sharp edge of the part, and the turns bunched there; crossing the
  rolling bands in the blend of the bands either side of them is what was
  kept.

## Not solved

- **A sharp edge that is not a flat between two rolling bands** is crossed
  with a corner: a pocket's sharp corner, a crease. It is said (CC227),
  not cured.
- **A floor with two peaks is refused.** One spiral goes round one peak.
  Where the two deep places of a floor are joined only by a channel
  narrower than the tool, as a pocket like a dumbbell, it is not refused:
  on a made-up one it was cut in eleven pieces, turning sharply in 196
  places and going back round its middle in 66, each of these said
  (CC227, CC231, CC230) but none of it what was asked for.
- **One direction of travel climbs on one wall and not the other.** No
  single spiral avoids it.
- **The middle of a floor cannot be run at full feed** by any path: its
  ovals are tighter there than a machine can follow at speed.
- **The stepover is a maximum, not a constant**: where a band is narrower
  than it is wide elsewhere, the turns close up and the path is longer.
- **Faces to machine or avoid are not offered.**
- **The time is mostly the surface's build**, as it is for Scallop
  (decision 0050).
- **Parts nearer than the tool's diameter** are refused. The tool then
  rests on both in the gap between them, the ground is one piece round both,
  and it is a band with three borders or a floor with two peaks. Dividing
  such ground between its parts is a design of its own.
- **One lattice covers the whole area**, however many separate pieces of
  ground are in it: many copies of a part on a large sheet share one node
  budget, and the grid may be coarsened for all of them (said by CC210).

## Arcs

With smoothing on, the spiral's short moves are fitted with arcs and lines
that join tangentially seen from above (`path::tangent`), where every other
strategy's are fitted with arcs that only keep within the tolerance
([decision 0015](0015-smoothing.md)). A controller with no setting for
rounding corners slows at a change of direction, so a join that turns is what
an arc program loses its feed at; the present fit left them, and on a user's
part the spiral fitted that way was predicted slower than the same path as
short straight moves.

- **Each piece is a biarc:** two arcs that leave a point of the path in the
  direction the piece before ended in and arrive at a later point in the
  path's direction there, meeting each other tangentially. The directions
  are the path's own, taken from the circle through each point and the points
  a millimetre either side. Pieces end at the path's points, each the longest
  that stays within the tolerance of the points it stands for, in space.
- **The height changes in a straight line along each piece,** so each arc is
  a helix a three-axis controller cuts. Seen from above the joins are
  tangent; the rate of climb is not: it may change at a join by up to one
  degree, under half of what the open controllers' corner rule passes at
  full feed at this feed and acceleration, and where the longest piece that
  stands would change it by more, the piece is kept and the join counted.
  Tangency seen from above is never given up for it. (Held hard, as it first
  was, it left pieces too short for an arc, and the straight moves written
  in their place kinked at every one.)
- **What a controller will take:** no arc under 8 mm in radius, so that the
  radii a controller finds to an arc's two ends, at the decimals the post
  writes in millimetres and in inches, agree within the tightest check
  found; no arc of a half turn or more; a piece that bows less than a
  thousandth of a millimetre is a line along the direction it leaves in.
  Where the path is tighter than 8 mm, the middle of a floor, the moves stay
  straight.

On a user's part: 6,932 moves where the straight program has 68,058 and the
present fit 2,683; no join turning over a degree seen from above where the
path's radius is over 10 mm; within the tolerance of the straight program
everywhere; 851 joins where the rate of climb changes by more than a
degree, where the path itself rises and falls a few hundredths over a few
millimetres. By the model of the controller, the straight program takes 5.53
minutes, the tangent fit 5.61 and the present fit 5.70. The model does not
count how many moves a second a controller can read: the straight program
asks 226 a second at its feed, the tangent fit 23. Which runs faster on the
machine is not known, and is to be timed there.

Smoothing stays off unless the job asks for it, so the spiral is posted as
straight moves by default.

Not done: the fewest arcs a tolerance allows (break points free of the
path's points, about half as many arcs by the literature's count); a height
that is itself smooth, which is what the rate of climb's jumps come from;
the other strategies, whose fit is as it was.

## The boundary followed exactly (2026-11-25)

An area with a limit of its own ended where the lattice's steps ended: the
surface was meshed over every lattice triangle whose three nodes were inside
the area or beside it, so the ground's edge, and the spiral's last turns
along it, went up and down a step of the lattice, a third of a stepover, all
round. On a user's bowl whose boundary was the part's outline from above, the
tool's centre on it, where the part is steep, the spiral turned sharply at
961 places, by 76° at the most. The spiral's ground now ends where the
boundary crosses the surface (`Asked::to_boundary`): a vertex of the
surface outside the area, the tool on the part there, is of a class of its
own, and the ground ends between it and one inside where the boundary is
crossed, found by halving the exact measurements along the side as any
other end of the ground is. On that bowl the edge is the boundary's own line
and no turn is sharp. Scallop keeps the lattice's edge: its fields read the
area's boundary from the nodes beside it.

## One peak inside the last turn (2026-11-29)

A round dish exactly centred, a 3 mm ball at a stepover of 0.5, was refused
as a floor of two peaks, the two named a sixth of a millimetre apart beside
its centre. On a floor of radius 5 the two were vertices of the surface
whose blend differed by 1.6 in 10,000, not neighbours, with a saddle between
them 7.5 in 10,000 below the lower, against a peak of 128. No two vertices
were level, so this was not a tie: the count already orders level vertices
by number. Nor was it the solve, which settles to a hundred-millionth. It
was the triangles: near a smooth peak the field hardly changes from one
vertex to the next, and where the lattice does not fall on the centre the
surface has short sides and thin triangles there, from the dish's facets
meeting at its centre, whose error in the field is more than the field
changes. Over 40 squares and 40 discs round each of two such dishes, floor
radii 5 and 8, 144 of the 160 areas were refused for two peaks this way;
the 14 that passed were the ones whose lattice has a node on the centre.

What the spiral cuts settles which is right. The disc's turns close in from
its border, each one closed loop, and end when what is left inside the
last is within half a stepover of it, or the next would be less than a
stepover across. The floor above the last turn's level is then the inside
of that one loop: one connected place, and the spiral goes round it whole.
On the dish of radius 5 the last turn is 0.115 below the top, against the
saddle's 0.00075. So where the first count of a disc finds more than it
should, its turns are drawn, and where they reach their end each one closed
loop, it is counted again with what is critical above the last turn's level
left out, its highest point the one peak. The first refusal stands
otherwise, and a floor that counts true the first time goes as before. A
second peak below the last turn, or a saddle below it, is refused still:
the two peaks a narrow bridge joins, two floors apart, and, on that dish, a
disc whose edge falls where the tool leaves the part, whose 48 extra peaks
lie round its edge. The place the spiral goes round is the highest vertex
in the count's own order, in the turns and in the path alike: the turns
took the first of two level vertices and the count the higher numbered, a
difference no job had met.

## Tests

`camcraft_geom::intrinsic`: a fan of slivers and a folded mesh end
Delaunay with their area, flips on a flat mesh keep true lengths, a fixed
edge is not flipped, triangles that do not close are mollified, the same
input gives the same output. `camcraft_geom::spiral_blend`: on a flat ring the
blend is the logarithm and on a flat disc the paraboloid; a ring's blend
has no peak or saddle, and the count finds what is known; turns on a flat
ring a stepover apart landing on its far border, and on a disc closing in
on its peak; the incomplete factor exact on a path; a ring one spiral out
one turn a revolution; smoothing taking out corners within its bound; the
spiral tightened where the step between turns changes quickly.
`strategy::spiral_3d`: a dome cut in one pass, the same on one thread and
on eight; two floors apart two spirals, each round its own peak, the same on
one thread and on eight; bands grouped by what they are joined to, a disc and
its ring one chain and a disc apart another, two discs joined refused saying
where; two peaks, a band round two holes (alone, and beside a floor apart
from it), a false peak and a turn that is two lines each refused; what is critical above a disc's
last turn its one peak, and below it two peaks or a saddle still refused;
a round dish exactly centred, at floor radii 5 and 8, one spiral round its
centre. `run::tests_spiral_3d`: a
made-up bowl with a flat rim cut in one spiral with no link, its three bands
and the flat between, within 2% of the stepover of itself a revolution
before, the rim's two edges each between two turns, the last on the Bottom
all round; outside in the same path reversed; the direction as asked on the
inside wall; sharp corners cut and said; faces and both ways refused; two
copies on an arranged sheet two spirals, each as the bowl alone, the link
between them a retract; and
`fixtures/stl/dish.stl` the same bowl, byte for byte. The session's checks:
two whole spirals are no spiral in pieces (CC230), and the second's finding
names it. The held job
`fixtures/jobs/dish.camcraft` roughs that dish and finishes it with a 3D
spiral, its programs held to their hashes on Windows and Linux; the session
test `a_new_3d_spiral` holds its figures on `ops_3d` and its CC227.

## Still open

- On evidence only: evening out the spacing, a second solve that asks for
  it, or the field mixed with Scallop's distances; the rolling bands
  crossed in one turn rather than filled; creases as edges to follow;
  floors with two peaks; the rim's edges taken exactly from the model.

## A boundary across the foot of a wall (2026-11-29)

An area whose edge runs on a level floor just beside the foot of a steep
wall, as the grain finish's split runs round the inside of the held dish,
ended its ground with spikes in it: the turn along that edge followed each
out and back, turning sharply at 108 places on the dish's ring, by 169° at
the most, and going back round its middle at 3. The spikes were on the
sides of the surface's prisms that run up a wall (level moves) from a ground
vertex to one past the boundary. Each end of the ground is found by halving
the measurements along such a side, and kept where the place found is
inside the area; but low on the wall, at the floor's height, a level move
touches the floor at once wherever it starts, so the place found does not
move across the boundary in step with the share along the side, and the
halving ended the ground away from the boundary, up to a lattice edge out.

Where such a side crosses the boundary, seen from above, the ground now ends
at the tool dropped there, its centre on the boundary: the surface is a
height seen from above, as every other end of the ground is found on it by a
drop or a level move, and the crossing is found exactly against the
boundary's own edges. A side whose drop there is not held as ground is
searched as before. On the dish's ring no turn is sharp and none goes back;
on a level floor with a wall at 72° rounding over to a rim, a ring along the
foot turned sharply at 148 places and went back at 12, and now at none; a
disc boundary 0.3 mm outside where a 2 mm ball's centre is as it first meets
the same wall turned sharply at 5, by 118°, and now at none. Halving the
side's other end to the first crossing where it is a lattice edge (drops)
was tried as well and changed nothing measured, so it was left out.
## A spiral for each separate ground (2026-12-02)

A user's job of two copies of a part on an arranged sheet, finished with a
3D spiral, was refused: *the surface's 6 band(s), 2 of them disc(s), do not
make one chain, each inside the next: there is more than one disc*. The
ground was built rightly: two pieces, one round each copy, each a chain of
three bands, the outside wall, the rim flat and the inside wall with its
floor. What refused it was the rule that every band of the ground join into
one chain. The same refusal met any job whose ground above the Bottom is in
separate pieces: copies on a sheet, two models in one setup, a part with two
bosses above the Bottom.

**The rule now.** The bands are grouped by what they are joined to, a border
of the one a border of the other point for point, as before; each group is
one piece of ground, and its bands are one chain by the rules as they were:
one disc at most, at the middle, two free borders where there is no disc,
every band of the group on the chain. Only "all the bands are one group" is
gone. A group that is no chain still refuses the whole operation, now saying
where; nothing is cut in part. Each chain is solved and cut on its own,
exactly as it would be alone, and the paths are joined by the linker.

**Their order** is fixed, the same on any number of threads: first the
spiral whose centre is nearest the area's least corner, then each next the
one that starts nearest where the last ended, seen from above; of two as
near, the first found. A job whose ground is one piece makes the same calls
in the same order as before and posts the same program; the held programs
did not move.

**What is said** is of each spiral: its passes, bands, revolutions, widest
gap, how far it is from itself a revolution back, its peak, sharp turns,
pieces off it and going back (`SpiralFound`); the operation keeps its
lattice, its faults and what laying found. Where there is more than one,
each warning and check (CC227 to CC231, CC234, CC235) names which, "spiral
k of n", and CC230 counts the pieces one spiral was broken into, so two whole
spirals are not two pieces.

**What was measured**, on that user's job, roughed and then finished, and on
the same job with one copy: two spirals, each one pass, every check passed
and nothing gouged. The first spiral's program is the one copy's, line for
line; the second's, over the second copy, is 0.004% shorter and makes 0.01
of a revolution fewer, its lattice falling differently on it. Each goes
anticlockwise round, climbing the inside wall with the clockwise spindle,
as the one copy does. Between them is the one link: the tool lifted at the
retract feed, across half a millimetre above the stock's top, down again
and in at the plunge feed onto the second floor's peak, as the first was
entered. (Since 2026-12-03 that link, from one part to another, goes across at
the retract height: [decision 0006](0006-2d-linking-and-arcs.md#from-one-part-to-another-at-the-retract-height-2026-12-03).) By the fitted model of the user's controller the two spirals take
14.4 minutes, the one copy's 7.4. Working them out took 2.3 times as long
as one copy's, measured beside other work on the same computer.

## The area a tolerance past the sweep (2026-12-11)

A plain block with a round hollow in its top, 100 by 100 by 25, the hollow
80 across and 20 deep, and a block 130 by 90 with an oval hollow 100 by 60,
each with its stock round it and no margin, were refused: *a band of the
surface cannot be blended: the band's borders meet at vertex …*. The vertex
named was not in the hollow but on the flank beside the block's outside
wall, where the ball goes straight down beside the part.

The spiral's area is the sweep, where the tool's centre may stand (the
stock's footprint, the tool's radius and the margin), kept to where the tool
touches the part and a tolerance past it, so that the ground's own edge, at
the Bottom, is found exactly. With no margin and the part's side the stock's,
the sweep's edge is exactly where the ball beside an upright side touches
it: the flank itself, and the lattice's outermost nodes on it. On that line
every measurement is decided by rounding. The flank's vertices came out
seven thousand-billionths of a millimetre outside the boundary beside nodes
exactly on it, so the ground ended at some and not at others, and was cut
into slivers up the flank that met one another at a vertex. Taking a place
on the boundary as in the area mended the round hollow but not the oval: the
tool dropped at nodes on that line touched the part at one height, another
or not at all, and the slivers left up the flank gave its floor 171 false
peaks.

**The area now reaches a tolerance past the sweep too,** as it reaches a
tolerance past where the tool leaves the part, for the 3D spiral and the
grain finish, whose rings it cuts: the boundary is then off the part, as it
is everywhere else, and the flank goes down to the Bottom all round, as it
does with a margin. Nothing past the sweep is ground but where the part
reaches past it, the stock smaller than the part or the margin less than
nought, and there it runs on no more than the tolerance. Scallop, which ends
its ground on the lattice beside the area rather than on its boundary, keeps
its area as it was.

The refusal itself stays: a band whose border passes through a vertex twice
is no ring and no disc, and has no blend; two pieces of ground meeting at a
point still make one. A boundary of the user's own drawn exactly where the
tool touches an upright side would meet the same rounding, and is not
mended.

Measured, the stock round the model with no margin and a 6 mm ball at a
stepover of 0.8: each hollow, with its flat floor and without, is one pass
from the floor's peak, over the hollow and the block's top, down its sides
to the Bottom and once round there, nothing gouged, no sharp turn, nothing
off the spiral or going back, its widest gap between turns under the
stepover. The held programs, whose stocks have a margin, did not move.

Tests: `run::tests_spiral_3d`, the round hollow with its floor and the oval
without, each one spiral ending on the Bottom beside the block;
`camcraft_geom::spiral_blend`, two discs touching at a vertex, one band,
refused as pinched there, either alone a disc.

## Turns from the blend's slope (2026-12-21)

The steps between turns are no longer searched for, each estimated, drawn,
measured and closed in on. The count of turns is one function of the blend,
found from its slope in one sweep over the band's triangles, and fitted to
the spiral as it is measured a revolution back: made gentler where it is
nearer itself than the stepover all across a step, then steeper where it is
farther ([decision 0128](0128-the-tools-surface-sampled-as-coarsely-as-it-allows.md)).
The stepover is a maximum as before, and the spiral is held to it by the
same measurement. CC234, the note that the search stopped at its bound, is
no longer raised. The blend is solved with a multigrid cycle from 4,096
unknowns, and a floor's triangles are cut finer round its peak.
