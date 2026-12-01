# 0042 — A view of the part along the surface, and Scallop moved onto it

**Status:** decided, 2026-11-21; stages A and B done · **Milestone:** 0.12

## Question

Scallop works out where its rings run on a heightmap: a flat lattice seen
from above, one height at each node, cut where the ground ends
([decision 0037](0037-scallop-to-where-the-tool-leaves-the-part.md)). Every
trouble it has had on steep ground since
[decision 0035](0035-scallop-over-every-slope.md) has been met with a patch
on that lattice. What should the field be measured on, and how is Scallop
moved onto it without changing what it cuts until the move is proved?

## What was found

- **Nodes are spread evenly seen from above, not along the surface.** On a
  user's bowl the lattice is 0.32 mm apart. On a wall at 80° neighbouring
  nodes are 2 mm apart up the wall; on an upright wall a whole wall is one
  lattice edge, 19.9 mm long on the block in the tests with a pocket off
  centre.
- **Where the tool leaves the part, the surface it rides turns upright**, and
  the points of the line there, found one lattice edge at a time, jitter in
  height from edge to edge: the bumps on the bowl's bulge
  ([decision 0038](0038-scallop-rings-blend-into-an-edge-at-a-slant.md)).
- **Two fronts of a field that meet inside one long edge cannot be drawn**:
  the field is a straight line along an edge between its two nodes. So a zone
  cannot yet be measured from every edge of it, and the rim's zones on the
  block with a pocket fall back to one field
  ([decision 0039](0039-scallop-zones-at-a-sharp-rim.md)).
- **A line was kept as places seen from above** and its height worked out
  again from the lattice when it was laid, though the field had known it:
  each point was found again in the lattice from where it was, its triangle
  by where it fell, a point on an edge put in whichever of the two triangles
  beside it the arithmetic of its place gave.
- **What lives with the heightmap today**, each a patch on it: a table of
  lengths for edges bent down a cliff, and a profile of each such edge by
  drops along it; a clamp on those profiles beside a strip; the ground two
  nodes deep round a strip; a band's count that falls back to its width where
  no whole triangle of the lattice is in it; the height of the line where the
  tool leaves the part bounded by a ramp's slope; and the rings below that
  line built by other means, blended down to level rings.

What else uses the lattice, surveyed the same day:

| Operation | Uses the lattice for | Moved by this plan |
|---|---|---|
| Scallop | everything: ground, zones, field, rings, spine, blend | yes, wholly |
| Pencil | its sheets and marching | later, if it measures better |
| Morphed Spiral | a flat field, its heights nought | no: flat by its nature |
| Parallel, Spiral, Radial, Project | only to find steep ground for the rings round the walls | optional |
| Contour, Ramp, Flat, Adaptive, pocket clearing | nothing | no |
| The simulator's stock | a heightmap of its own | separate work |

## What was decided

**Three views of the part, all asking one source**, where the tool rests
(`Seat`):

1. **From above at a point**, a drop: as now.
2. **At a height**, a slice: as now.
3. **Along the surface**, new: a triangle mesh of where the tool can rest,
   every node a real tool position, every edge no longer than about the
   pitch measured along the surface. A wall gets as many nodes as a floor.

It lives in `camcraft_geom` as a general type, tested on its own. The march
already asks nothing seen from above of the surface it runs on (its nodes,
which are defined, the triangles round each and a node's place), so it runs
on the mesh unchanged. What assumes the view from above, and changes: finding
a triangle, a height or a field's value from where a point is seen from
above; lines of a field placed seen from above; "anticlockwise seen from
above"; and Scallop's own arithmetic on the lattice (the strips' flood fill
and Euler count, seeds found by a box round a line, ids below the lattice's
count taken as whole triangles, ranges of node ids).

**Four stages, each landing on its own and proved before the next:**

- **A. A line carries what the field knows. No program changes.** A line of
  the field is a line on the surface: each point where it crosses an edge
  knows that edge, its two nodes and how far along, and its height there,
  and each piece knows the triangle it runs through (`isoline::Mark`). A
  point put between two, where a line is split to judge its slopes or
  clipped to the area, lies on the piece between them, in its triangle, its
  height theirs between, which is that triangle's plane. Laying a line
  finds nothing again from where it is seen from above: the height is the
  point's own, a bent edge's profile is asked of the edge the point lies on,
  and the way down is the triangle's the line runs through. A field's value
  at a ring's point, for the spine and for the rings near the outer boundary,
  comes from the edge it lies on, between its two nodes. The ground's edges
  and the spine stay on the surface from where they are made to where they
  are laid, each point of an edge the cut it is and each piece along the
  triangle that closes its cell. What is seen from above by nature keeps a
  lookup from above, and only it: the area's own rings, the feet of the
  area's boundary where a field starts, and the area itself, which piece of
  it a line lies in and the clip to it. *Proof:* every program the same to
  the last posted digit, or each difference explained as rounding (below).
  *As done:* two questions of a line's point are still asked from above,
  the way down where a point is laid round a wall, and the triangle a
  ring's point seeds a spine's field from. On an edge each was either of
  the two triangles beside it, whichever the arithmetic of the point's place
  gave, and what is cut depends on which. Taken from the triangle the line
  runs through, Scallop on `ops_3d` inside out fed 14.898 m where 14.886 and
  lifted once more, its points up to 0.12 mm from where they were, and on a
  user's bowl with nothing avoided the spine moved and the rings round it up
  to 0.53 mm. Those are program changes, so they wait for stage C.
- **B. The mesh type, built from today's lattice one for one. No program
  changes.** An explicit mesh in `camcraft_geom` (nodes with their places
  and a class, triangles, neighbours) implementing the surface's questions;
  the questions seen from above move to a trait of their own, which the
  lattice implements. Built from the lattice and its cuts in the same node
  and triangle order, so the march, the lines and their nesting come out
  identical. Scallop's arithmetic on the lattice rewritten on the mesh: strips
  by neighbours and the mesh's own Euler number, V − E + F; seeds and feet
  through a small index seen from above; no ids below the lattice's count.
  *Proof:* as A. It is the largest change and changes nothing a user sees;
  that is why it is a stage of its own.
  *As done:* the surface's questions are split in two. `TriSurface` is what
  any surface answers: its nodes, a node's place, its triangles, the
  triangles at a node, a triangle's slope, and a field's value at a point of
  a triangle; `FromAbove` is what only a surface laid out from above
  answers: where a node is seen from above, the triangle over a place, the
  height or a field's value at a place, the way down a triangle and the
  grid's pitch. The lattice and the grid cut answer both; the march, the
  lines, their nesting and a line's point ask only the first.
  `surface::SurfaceMesh` is built from the grid cut one for one: each node
  with its place, its class (a border node's is what lies past it), its
  band, and where it came from (sampled at a node of the grid, or made on a
  band's border); each triangle with its id and corners and whether it was
  kept whole or is a piece of a cut cell; the triangles round each node in
  the grid cut's order; and the edges round each band. Scallop runs on it:
  the fields, the lines, the zones, the bands, the spine and the edges of
  the ground. Its arithmetic on the lattice went: the strips are a set of
  nodes joined through the triangles they share, their holes counted as
  `V − E + F`, where they were nodes joined across cells and Gray's count on
  squares of four. The ground two nodes deep round a strip is still asked
  seen from above, of the nodes sampled within two pitches of it either way,
  as the box five nodes wide was: it is for ground narrow seen from above,
  and goes in stage C. Asked as two steps through the triangles, it let
  through strips the box kept as ground, on three bowls in the tests. A
  band's spacing
  is measured on the triangles kept whole, where it was those numbered below
  the lattice's count; the nodes beside a spine are those sampled near it,
  found where they were sampled, where they were a box of columns and rows;
  where the ground ends, which nodes are inside the area, the boxes round
  the zones and the nodes never reached are asked of the mesh's nodes, where
  they were ranges of node ids. The grid cut stays beside the mesh as what
  is under a place seen from above, used only where the place is seen from
  above by nature and by the two questions waiting for stage C. Parallel's
  and the projected finishes' steep ground, Pencil and Morphed Spiral stay on
  the lattice.
- **C. No edge longer along the surface than the bound. Programs change.**
  Every edge longer along the surface than about 1.5 pitches is split at its
  middle along the surface, the new node a real tool position, dropped or,
  up a wall, found beside it at that height, classed as every node is, until
  none is too long: in a fixed order, the drops in parallel. The cliff
  table, the bent profiles, the clamp beside a strip, the ground two nodes
  deep round a strip, the band's fallback and the lattice's single-precision
  heights go. The node budget counts the mesh's nodes, and how many more a
  steep part needs is reported. Measured on a user's bowl in both orders,
  with and without its floor's group, on the block with a pocket and on the
  test parts: height reversals on the bulge, ring spacing up walls, lifts,
  feed, the simulated stock, run time and node count. *Kept only if* no run
  lifts more, leaves more or bumps more than before, in no more than about
  half as long again.
  *C1, as done:* nothing about a line of the field is asked from above. A
  point on an edge has a triangle either side, the one the line comes to it
  through and the one it leaves it through; it is on steep ground where
  either is steep, its way down the mean of the steep ones', each by the
  triangle's own plane. Asked of the one triangle on the stretch to the next
  point, the pocket's inside corner on `ops_3d` lifted once more: a point
  there had the wall's triangle one side and a gentle one at the corner the
  other, the stretch was dropped seen from above along the wall's foot, and
  a drop a hair inside where the tool's path stands upright rests on the
  rim, 4 mm up (−21.08, −10.00, Z15.96, then down to Z11.14). Where either
  triangle is steep the ground under the point turns steep, and placing it
  round the wall at its height is the better conditioned. A spine's seeds
  are the corners of the triangle the ring runs through; a triangle's slope,
  way down and values are worked out on its own plane, so an upright one
  has answers; the mesh's sampled nodes hold the drop's own height, where
  the grid narrows it to single precision. On `ops_3d`'s Scallop, both
  orders lift twice fewer (2 to none), passes broken at a wall fall from 24
  to 4 and the length fed by 0.1 to 0.2%, every check as before; a user's
  bowl in both orders, with and without its floor's group, is unchanged in
  feed, lifts, contact gaps and simulated stock.
- **D. Use what it gives, each a change of its own with a rule for keeping
  it.**
  1. A zone whose rings do not blend into its outer edge is measured from
     every edge of it, the fronts meeting on a wall now drawn; the fallback
     to one field goes, and the rings stop climbing a pocket's rim in either
     order.
  2. The mesh runs on down the flank below where the tool leaves the part,
     to the Bottom, the tool touching with its side: the rings below that
     line become rings of the same field, and the rings blended below it and
     Scallop's level rings go. The line where the tool leaves the part stops
     being a special place.
  3. Pencil moved onto the mesh, if it measures better there.

**Left for later, and separate:** the mesh's nodes refined against the
model's exact surface, the mesh finding where and the surface saying exactly;
and the simulator's own heightmap of the stock.

## Considered and not chosen

- **A finer lattice where the surface is steep.** Seen from above a vertical
  fall has no width to refine: each halving of the cell shortens the band it
  misses by only √2 (decision 0037).
- **More patches on the lattice**, one a trouble: each has made the next
  harder to see, and the rim's fronts on an upright wall cannot be patched.
- **The mesh first and the lines after.** Moving the lines onto the surface
  first, on today's lattice, separates what changes the code's shape from
  what changes the programs, and proves the first against programs that must
  not move.

## Figures

**Stage A.** Each program posted before and after, compared byte by byte:
the router jig and the sheet in `examples/`, a new Scallop on `ops_3d` inside
out and outside in, and a user's bowl's job with its floor's group and
without, inside out and outside in.

| Program | Lines that differ | Most any coordinate moved |
|---|---|---|
| Router jig, roughing and finishing | none: byte for byte | |
| Sheet, its five programs | none: byte for byte | |
| `ops_3d` roughing, either job | none: byte for byte | |
| `ops_3d` Scallop, inside out | 355 of 64,740, 2 points more or fewer | 0.007 mm |
| `ops_3d` Scallop, outside in | 227 of 62,336, 3 more or fewer | 0.007 mm |
| A user's bowl, roughing and Parallel, all four jobs | none: byte for byte | |
| The bowl's Scallop, floor avoided, inside out | 389 of 61,422 | 0.005 mm |
| outside in | 172 of 56,752 | 0.011 mm |
| The bowl's Scallop, nothing avoided, inside out | 286 of 59,474 | 0.011 mm |
| outside in | 172 of 57,879 | 0.011 mm |

Of the lines that differ, about three in four moved by one in the last
digit posted. Every program passes the same checks with no gouge, feeds
the same to a tenth of a millimetre (on `ops_3d` inside out, 14.8861 m where
14.8862), goes the same way at rapid and lifts as often; the simulated stock
has one column more over a millimetre above the part on `ops_3d` (7,355 of
them), and outside in its shank meets the stock on 364 moves where 363, as
deep as before.

What moved is rounding. A point's height is now the one it carries: on an
edge, linear between its two nodes; at a cut of the ground's edge, the
cut's own, which is exactly where the drop there rests. Before it was
worked out again from the triangle found under the point, a bent edge's
profile through the point found by its place, and it differed from that in
the last bit. Where a point is laid round a wall, the search across the
slope first asks whether the tool dropped at the point itself rests at or
above that height; at a cut it rests exactly at it, so that last bit decides
the first step of the search, and the point found moves by up to a
hundredth of a millimetre along the wall. Laid with the heights worked out
as before and everything else as now, `ops_3d` was byte for byte and the
bowl one line in a digit.

**Stage B.** The same programs, posted with stage A and with Scallop on the
mesh, compared byte by byte: every one of them, the router jig's two, the
sheet's five, `ops_3d`'s four and the user's bowl's twelve, byte for byte,
with the same checks, lifts and feed. The strips found on the drops' own
triangles were the strips found across cells, node for node, on every part
the proof and the tests run: on the bowl 25,695 rolling nodes kept, on
`ops_3d` 8,487.

The mesh holds what the grid holds without arithmetic: each node's place in
full and each triangle's corners, where the grid works them out from a
node's column and row: about 90 bytes a node, so on a grid at the budget of
2²³ nodes some 800 MB more than before, and on a grid a hundredth of that,
as most jobs', some megabytes.

## Still not done

- The way down where a point is laid round a wall, and a spine's seeds, are
  still found from above (above): for stage C.
- Stages C and D.

## Later (2026-11-23)

The rest of stage C, and stage D2, were replaced by a surface built from
exact crossings: each vertex a drop at a lattice node, a level move's first
entry along a lattice edge at a level, or the foot of an upright wall, the
walls and the flank beside the part faces of it, cut at the Bottom. The cliff
table, the bent profiles, the grid cut, the levelling of where the tool leaves
the part and the rings below that line went with it
([decision 0050](0050-the-tool-surface-from-exact-crossings.md)). Stages D1
and D3 are still open.
