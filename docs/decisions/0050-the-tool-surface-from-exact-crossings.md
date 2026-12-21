# 0050 — The tool's surface, built from exact crossings

**Status:** decided, 2026-11-23; stage 1 done · **Milestone:** 0.12

## Question

Scallop measures its rings along the surface of places the tool's tip can
be. It found that surface by dropping the tool from above at each node of a
flat lattice, and every trouble it has had on steep ground since
[decision 0035](0035-scallop-over-every-slope.md) was a patch on that one
measurement ([decision 0042](0042-a-view-of-the-part-along-the-surface.md)
lists them). Stage C of decision 0042, splitting the lattice's long edges
with nodes found by drops and joined by rules of its own, broke its own
triangles wherever it put a point at its true place, twice, on real
programs. What was wrong, and what should the surface be made of?

## What was found

Three things follow from a heightmap, and each patch so far was against one
of them:

- **A wall is one cell wide, however exact each drop is.** Its place is
  known only where a lattice line crosses it. That is the known weakness of
  the representation.
- **On steep ground a drop is the wrong measurement.** A hair sideways is a
  lot of height. Where the tool leaves a bulging part it is worst: a
  hundredth of a millimetre of facet moves the height by tenths, and no finer
  tessellation cures it. A move sideways at a fixed height is well behaved in
  the same place.
- **Where the tool leaves the part was an edge with heights of its own**,
  the ill-conditioned ones, levelled to a ramp's slope; the rings laid from
  it rose and fell, and below it the rings were built by other means and
  blended down to level rings.

The cure for a one-direction model is to measure along vertical lines and
along level lines too. camcraft already has both measurements, exact: the
drop, and the level move until the part first rises above the tool
([decision 0049](0049-where-and-how-the-tool-touches.md)). A mesh built from
exact crossings by a fixed rule keeps every crossing as a vertex, so every
vertex is a true tool position and its triangles cannot cross one another.

## What was decided

**One surface: where the tool's tip can be, walls included.** The tool only
gets wider upward, so a place is blocked exactly when the tip is below the
drop there. The surface is the drop's surface made whole with an upright face
wherever the drop leaps, and below where the tool leaves the part it goes
straight down beside it, to the Bottom (`camcraft_geom::tool_surface`).

**Sampled along three directions on the lattice Scallop already has:**

- each lattice node, at its drop;
- each lattice edge and diagonal, at each level where one end is blocked and
  the other clear, levels a lattice pitch apart up from the Bottom: where a
  level move at that height from the clear end towards the blocked end first
  goes into the part. That is the wall's true place at that height, or the
  true place on a steep slope;
- each lattice edge between two drops, the foot of what stands on the lower
  end's floor: where a level move at that drop first goes into the part, so
  the surface follows the floor to the foot of a wall and then the wall.

**Joined by a fixed rule, cell by cell.** Each lattice triangle between two
levels is a prism. Which of its corners are blocked is decided by the drops
alone, so the joins can never disagree with themselves; the level moves only
say where the vertices are. A small table of eight cases gives each prism's
polygon, and each polygon is cut into the triangles of which none lies in a
face of its prism and whose smallest corner is largest, a crease between two
feet kept as an edge. Every edge inside the mesh is two triangles'.

**What holds the tool at each vertex** is told by one rule, by what the tool
does there: a node's from its drop, a level vertex's from its level move. The
ground is the surface where a face machined holds the tool, cut where that
changes along the same exact measurements.

**The rings start from the level cut at the Bottom.** Where the part stands
up out of the Bottom, the surface is cut there, and that cut is a level ring,
exact and smooth. From the boundary in, it is where the field starts, and the
rings on the flank beside the part, over where the tool leaves it and onto
it are all the field's own: there are no level rings below where the tool
leaves the part any more, and nothing reads that line's height. The rings
wholly down the flank, nothing under the tool, are cut first, from the top
down, the last of them the cut at the Bottom, so none is cut under material
a ring above it has yet to take; the field's rings over the part follow from
where the last of them ended (decision 0041). Which rings those are, the
surface knows from how it was built: a level vertex over a lattice edge from
a node off the part to one on it is the flank's, marked as it is made, and a
ring is the flank's where every point of it lies on such vertices. No drop is
asked: a ring point there is where the tool's side touches the wall, and a
drop there comes out either way by rounding.

**Each ring point is laid by the face it lies on.** Where a triangle beside
it is gentle, a drop at its place; where one is steep, a wall or the flank, a
level move at the point's own height to where the part first rises above the
tool. Both are exact, and each is well behaved where it is used. Every move
still passes the check on the part, as before.

**The march asks of a corner only that the update across it be causal**
([decision 0048](0048-the-march-on-any-triangle.md), its later section): a
level vertex can lie almost on the line between two neighbours, its corners
165 to 179°, and was given the way along an edge, a false peak the rings
ringed round.

**What was removed:** the cliff table and its bent edges, with the drops
along them; the levelling of where the tool leaves the part
(`ground::level_where_it_leaves`, `lowest_within`); the rings blended below
that line and the level rings below the field's reach (`blend::below`,
`rings::below`); the grid cut where the ground ends, with its islands and
borders (`CutGrid`, `cut_where_it_ends` on the grid); and the report's
highest point of where the tool leaves the part. The lattice, the drops, the
mesh Scallop reads through (decision 0042, stages A and B) and the march
stay. Scallop's report gives the surface's vertex count beside the lattice's
node count; the node budget still counts the nodes.

## What moved

Measured on every example job and a user's bowl's four Scallop jobs (the
floor avoided and not, inside out and outside in), each program posted before
and after, and three runs of each for the time.

| | before | now |
|---|---|---|
| A user's bowl, its outside rings: height reversals over 0.02 mm | 1,997 to 2,045 | 16 to 34 |
| A user's bowl: lifts | none | none |
| A user's bowl: length fed | | 4 to 5% less |
| `ops_3d`, a new Scallop: passes broken at a wall | 9 | none |
| `ops_3d` Scallop inside out and outside in: passes broken at a wall | 4 | none |
| `ops_3d` Scallop inside out and outside in: length fed | 14.89 and 14.47 m | 13.52 and 13.55 m |
| The passes job's Scallop band: lifts, rapid | 24, 1.04 m | 4, 0.21 m |
| A user's bowl: run time | | 11 to 39% longer |

Every check passes and nothing gouges. The passes down a user's bowl's wall
are now a stepover apart where before they bunched at a sixth to a half of
it, which cut that band over: so on two of the bowl's jobs a little more of
the stock is left in all (1.2% and 0.3% more), and on the other two less
(1.4% and 0.5%). Outside in on `ops_3d` the tool's shank no longer meets the
stock, where it did on 364 moves, 10.9 mm deep. The simulated stock on all four
of the bowl's jobs now has one column over a millimetre above the part, a
lone spot the programs before left standing too.

**Where the time goes:** building the surface. On a user's bowl the level
moves and the prisms take 32 to 37% of the run where sampling took about 4%,
and cutting the surface where the ground ends 8 to 13% where about 5%. On
`ops_3d`, a job of about 5 s, the Scallop's ground takes 1.8 s where 0.4.

**The other programs that moved** are the ones that follow a Scallop in the
same setup: Parallel, Contour, Spiral and Radial after `ops_3d`'s and the
passes job's Scallops. Each line that changed is an approach or a retract
height the safe distance over the stock, and the stock the Scallop before
them left moved (on `ops_3d`'s Contour, for one, a retract over stock left
0.25 mm lower moved 0.30 mm down). The two exceptions: the passes job's
Parallel band, whose entry off the part is now ramped where it plunged, and
that job's Scallop band, whose level passes off the part are at whole
millimetres where they were 0.156 above. The router jig and the sheet are
byte for byte as before.

## The rings down the flank, and the links beside the part

Two faults were found once the rest was in, both on the bowl in the tests cut
from the boundary in, where it lifted once more than before.

- **No ring was found to be the flank's.** The rings wholly down the flank
  are to be cut first, from the top down. The rule that found them dropped
  the tool at every point of a ring and asked whether it rested above the
  point or on nothing; on the flank's upright faces a drop is decided by
  rounding (on that bowl 1 point of 274 on the ring at the Bottom failed it,
  and 4 of 274 on the next), so no ring was the flank's and the skirt was cut
  from the Bottom up. The surface now marks the flank's vertices as it builds
  them, and the rule reads that (above). The skirt is cut at 1.8 and then at
  the Bottom, and the field's rings follow; on `ops_3d` outside in this takes
  the shank out of the stock, and on the passes job's Scallop band a ring
  beside a wall above the band's Bottom is now cut first, and the band lifts
  once more.
- **A link beside the part was refused where it kept out of it.** A link
  staying down with an end off the part was refused wherever the part along
  it reached above its lower end, a stand-in from before the tool along every
  link was asked exactly whether it keeps out of the part (decision 0045),
  and so it could never rise from beside a wall onto the part. It is now
  refused for the part only where that exact question says the tool goes in;
  the stand-in is kept for a surface that cannot answer it, a stand-in for
  the part in the linker's own tests. Of the programs, the router jig's
  finish lifts twice less, rising at feed from beside the part onto it, and
  `ops_3d`'s Parallel and the passes job's Spiral, Radial and morphed Spiral
  each join one pair of passes with a straight feed where a lead-out and a
  hop; nothing else moved, and no check changed.

What remains is in the list below: on the bowl in the tests the step from the
flank onto the part still lifts.

## Not solved

- **The time to build the surface**, more than ten times what sampling took
  on a user's bowl.
- **A slot the tool barely fits.** The free space is thinner than a cell and
  can be missed, as the lattice misses it. One more exact question per
  blocked edge would find it.
- **Small steps in the first ring under a rim**, from the facets of the
  band's edge: its heights step stretch by stretch round a user's bowl, the
  same along each stretch whether a vertex is a drop or a level move, and
  that ring holds 12 of the 17 reversals left on one of its jobs.
- **A tiny loop where one vertex sits on a ridge of the field.** On
  `ops_3d` outside in the last pass ends with a loop 0.13 mm across round a
  single level vertex on the crease where two fronts meet, its neighbours
  half a cell off it either side: a peak of the mesh's field, not of the true
  one.
- **Rings bunching at the Bottom when cut inside out under a tilted line
  where the tool leaves the part.** On a user's bowl the last eight rings
  bunch just above the Bottom on its low side, about half of each nearer the
  next than half a stepover, where before half as much again bunched higher
  up, above the level rings.
- **A constant stepover along the surface is not a constant cusp height on
  the part.** It is what Scallop has always done; the correction is
  published for ball cutters only.
- **Three or more feet meeting in one cell** have not been looked at.
- **Outside in, the step from the flank onto the part can lift.** On the bowl
  in the tests the last ring down the flank, at the Bottom, and the first over
  the skirt's top edge are 0.10 mm apart seen from above and 1.59 mm in
  height. The straight link between them would take the tool into the
  skirt's edge, so it is refused; the way over the part, up the wall and
  onto it, would fit, but is not tried where an end of a link is off the
  part. Of the test's two lifts it is one, the program's last the other.

## Considered and not chosen

- **Rings on the part's own surface**, the best published route, for ball
  cutters only and with gouging and tight corners left unsolved.
- **Offsetting the part's triangles**, which needs self-intersections
  trimmed, with no robust method for flat or bullnose cutters.
- **Exact faces from the model as the main representation**, which fail on
  trimmed edges, gaps and several contacts at once.
- **Stage C of decision 0042**, points down walls found by drops on the
  lattice as skeleton, joined by rules of their own: putting its points at
  true places broke its own triangles.

## Places nearer than the surface resolves them (2026-11-25)

A level a hair above a node's drop, the tool's tip a few hundredths of a
micron over the floor there, made each level move from the node go in at
once, and their vertices a fan of slivers round the node's own, one place to
a tenth of a micron. A field solved over them cannot tell them apart: on a
user's bowl a vertex of such a fan beside the 3D spiral's border came out
9e-10 under the border's value on one computer, where on another the spiral
was refused for false peaks at that very place, and with the part turned a
thousandth of a degree it was refused on the first too. Places are resolved
to `Lattice::close`, a hundredth of the tolerance, so vertices nearer than
that are one: a level vertex that near either end's own vertex is that
vertex, and a crossing where the ground ends that near either end of its
side is that end. The nearest any vertex off a band's border then came to a
false peak on that bowl was 9e-5, where the blend is solved to 1e-8, and
turned a thousandth and a hundredth of a degree it ran. Still open: the
level vertices up a hollow narrower than that, near each other but near no
node, are made one only within rounding; made one at the same reach, they
folded the mesh on that bowl and on a made-up one (an edge two faces ran
the same way along), so making them one needs the polygons cut again round
them.

## Tests

`camcraft_geom::tool_surface`: a slope, a step with an upright wall, a
pocket and a dome leaving the part; each case of the table alone and all in
one mesh; feet only under a wall, never cut off in their upright face, and a
crease between two feet kept; a vertex almost on a line joined across; the
ground ending where its class changes, at a pocket's wall's foot and, on the
dome, at the Bottom; and the same mesh and the same cut every time.
`run::tests_bowl`: rings a stepover apart up an upright wall to its top and
down a bulge to where the tool leaves it, the rings down the skirt to the
Bottom, the band into a tilted bulge, and a bowl finished in one family of
rings, as before. `strategy::scallop`: a block on a floor below the Bottom,
its rings down the flank a tool's radius from its sides, where a drop comes
out either way, cut first and from the top down.

## Still open

- On evidence only: vertices on the surface's creases from the contact's
  normals; the slot question; the heat method on the same vertices joined
  along the surface, if thin triangles fail the field's measure.
- Zones measured from every edge of them (decision 0042, stage D1), and
  Pencil, Contour's levels and Parallel's steep ground read from the same
  surface.

## Sampled as coarsely as the surface allows (2026-12-21)

For the 3D Spiral the lattice is now asked only where the surface needs it
([decision 0127](0127-the-tools-surface-sampled-as-coarsely-as-it-allows.md)):
its cells are gathered into squares kept whole where the surface is flat or
a straight wall. A square kept plain has no level cut across it, a wall
square is cut at the levels only along the sides of its eight triangles,
and the node budget counts the drops made, not the lattice's nodes. Where a
square is the lattice's own cells, and for Scallop everywhere, the surface
is built as this record says.
