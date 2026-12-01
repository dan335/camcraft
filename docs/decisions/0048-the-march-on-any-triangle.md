# 0048 — The march on any triangle

**Status:** decided, 2026-11-22 · **Milestone:** 0.12

## Question

Scallop's field is a distance along the surface, worked out by fast marching
(`camcraft_geom::geodesic`, [decision 0009](0009-scallop-distance-field.md)):
a node is given its distance from a front carried across a triangle from the
two corners already known (Kimmel and Sethian, 1998). That update holds only
where the triangle's angle at the corner given its distance is not obtuse.
At an obtuse corner the front would come from outside the triangle, and the
march gave the corner the way along the nearer edge instead. On the lattice
the ground has been sampled on, a tenth of the triangles are obtuse, and the
field is true to within 3% of its slope on 99.8% of the area. A ground with
real nodes down a wall ([decision 0042](0042-a-view-of-the-part-along-the-surface.md),
stage C2, the rest of stage C after C1: the long edges split) is made of near rectangles cut by a diagonal and a little skewed,
nearly every one with a corner a little over a right angle. What does the
march do on such a mesh, and what should it do?

## What was found

On ladders of such near rectangles the field's rise per millimetre, 1
everywhere for a true distance, was within 3% of 1 on only 84 to 90% of the
area, neighbouring triangles alternating 0.55 and 1.5: each obtuse corner
given the way along its edges, the distance drifted toward distance along the
edges. On the meshes the tests now hold, the old march carried a plane front
with errors of up to 1.14 mm on cells 0.1 by 0.3 mm with corners of 95°,
0.23 mm on a ladder of cells a hundredth as wide as tall sheared 2°, and
0.31 mm on nodes jittered by 0.3 of a pitch; from a point on the sheared
cells its error was 1.85 mm, and did not fall with the pitch.

## What was decided

**The second half of Kimmel and Sethian's method: an obtuse corner is split
by a virtual edge**, found by unfolding:

- Before the march, each corner C of a triangle (C, A, B) whose angle is
  obtuse by the triangle's three lengths, as the update judges it, is laid
  flat with C at the origin. The directions that would split its angle into
  two, neither obtuse, lie within a right angle of CA and of CB: a sector of
  the angle.
- The triangle across AB is unfolded into the same plane by its lengths. If
  its far corner W lies in the sector, the walk stops there; otherwise it
  goes on across whichever of that triangle's two far edges the line halving
  C's angle leaves it by, and so on.
- It stops at the first corner in the sector, at the surface's edge (or an
  edge more than two triangles share), at a triangle its lengths cannot
  make, where it comes back round to where it started, or after **32
  triangles**. A corner a little over a right angle is split by the first or
  second.
- The corner is then updated from two virtual triangles, (C, A, W) and
  (C, W, B), each given by its three lengths in the unfolded plane; C to W
  is a straight line across the triangles unfolded, a way along the
  surface. A node settling updates its real triangles as before and every
  virtual triangle it is a corner of, so they are indexed by A, B and W: C
  is no neighbour of W. Where only one of a virtual triangle's two source
  corners is settled, the way along its edge is the candidate, as for a real
  triangle.
- A corner not split keeps the update it had. The march settles nodes in
  order of distance, ties by node number, and the virtual triangles are
  found in order of triangle and corner, so the field is the same on any
  number of threads.
- **What it found is kept.** `geodesic::Unfolded` holds the virtual triangles
  of one surface with its positions and lengths, made once and marched from
  any seeds; `march` and `march_along` are the one-shot form built on it, and
  Scallop's ground makes it once for all its fields. `Unfolding` counts the
  obtuse corners, how many were split and why each other was not, and
  Scallop's report carries the counts (`ScallopReport::unfolding`).

**The exception: no unfolding through a bent edge.** An edge with an `along`
length, down a cliff that turns onto the floor inside the cell, is bent
inside its triangle, so that triangle is not flat, and laying it flat by its
three lengths is not unfolding the surface. A corner whose own triangle, or
any triangle on the way to W, has such an edge is not split and keeps the
update it had. Split through them, the lengths do not agree with one another:
a diagonal's profile down an upright wall is about √2·p + D long where the
wall unfolded makes it √(p² + (p + D)²), so a corner that is a right angle on
the unfolded wall is some 114° by its lengths. Split by those, a ring down
the upright wall in Scallop's tests was 0.035 mm from level where the test
holds 0.03 (0.021 before), and the block with a pocket off centre lifted 5
times where 4; with those corners left as they were, both are as before.

## What moved

Nothing. Every golden program, on Windows and on Linux, is posted byte for
byte as before. On today's grounds nearly every obtuse corner touches a bent
edge: on `ops_3d`'s two grounds, 2902 obtuse corners of which 32 are split and
2870 touch one, and 2630 of which 64 are split and 2566 touch one. No corner
reached the surface's edge or the bound of 32 there. The few split move the
field by less than a posted digit.

The march over `ops_3d`'s Scallop, on one thread, eight fields over its two
grounds: 0.052 s before; 0.074 s with the corners found again for each field;
0.059 s with them found once per ground, 0.005 s of it finding them. The job
takes about 5 s.

## What it is for

A ground with real nodes down a wall, where the cliff's bent edges go
(decision 0042, stage C2). There nearly every triangle has a corner a little
over a right angle, no edge is bent, and the field is true where the old
march drifted toward distance along the edges.

## Tests

`camcraft_geom::geodesic`: a plane front carried exactly, to 1e-9, across
the sheared cells (eight directions), the ladder (five) and the jittered nodes
(six); a point source first order on the sheared cells; each failing without
the split. An obtuse corner at the surface's edge given the way along the
nearer edge, as before; one past the bound counted; the same mesh with and
without one bent edge, split with none and not split with it; a surface
unfolded once marching as each march would, bit for bit.

## Later: the update across a triangle at any corner (2026-11-23)

**What was refused.** The update across a triangle was taken only where the
corner updated was not obtuse. At an obtuse corner it was refused outright,
and the corner was left to its split, or, where none was found, to the way
along the nearer edge.

**Why that was too strict.** Whether the front comes to a corner through the
triangle does not hang on the corner's angle. A front that has passed both
other corners and comes to an obtuse one from between its two edges gives it
its value as surely as at an acute one. Where it bit: on the tool's surface
built from exact crossings, a vertex a level move puts in can lie almost on
the line between two neighbours, its corners 165 to 179°. The sector a split
needs is then 1 to 15° wide, unfolding runs to the surface's edge or to its
bound without a corner in it, and the vertex was given the way along an edge,
a tenth of a millimetre or more above every neighbour: a false peak, which the
field's lines ring round.

**What is asked now.** One test at any corner, acute, right or obtuse
(`geodesic::causal`): the front reaches C after it passed A and after it
passed B, and the way back along it from C lies within the corner, some of
the way to A and some to B, neither share less than nought. Where it holds,
the update across the triangle is taken; where it does not, a split corner
has its virtual triangles and any other keeps the way along the nearer edge,
as before. A discriminant below nought by a billionth of the square of the
quadratic's middle term or less is taken for nought: a front running along
the far edge, its double root, which `causal` then judges.

**Its limit.** A front that comes to a corner before the further of its other
two is not causal there, rightly, and a corner with no split still keeps the
edge. On a near-straight star the front can reach the vertex a hair before its
neighbour along the same level line, and then the false peak stays. Those are
the mesh's to remove, a vertex with no near-straight star, not the march's.

**What moved.** On `ops_3d`'s grounds, from the boundary in, 13 nodes along
the middle of the part stood more than a fiftieth of a stepover above every
neighbour, and 3 do now. That finish's last pass no longer runs 2.5 mm back
along the middle to a loop 0.1 mm across, round one of them, put 0.04 mm high;
a ring cut just before it turns 0.12 mm short of where it did at its narrow
end, between two more; nothing else moves by more than 0.06 mm. From the middle
out, no point moves more than 0.30 mm from the other program's path, and
13.534 m is fed where 13.518 m was. Lifts and warnings are as they were on
both.

**Tests.** An obtuse corner at the surface's edge whose own update is causal
takes it, the plane front to 1e-9; one whose update is not keeps the edge; a
node 165° and 177.5° from straight between two others takes the front square
across, to 1e-9; an obtuse corner whose own update is not causal is split and
carried exactly; and the corner beside a bent edge, unsplit, holds the plane
front's 10.0 where it held the edge's 10.134.

## Still open

- Whether a run should say when corners reach the bound or the surface's
  edge: the counts are in Scallop's report, and nothing reads them yet.
- The cliff's bent edges themselves, which stage C2 replaces by real nodes;
  until then the corners round them keep the old update. (Replaced: the
  tool's surface has real vertices down every wall, and the exception was
  taken out; see the last two sections.)

## Later: no bent edges in Scallop (2026-11-23)

Scallop's ground has no bent edges any more: the tool's surface has real
vertices down every wall
([decision 0050](0050-the-tool-surface-from-exact-crossings.md)). The march
still takes an `along` length and keeps the exception for it, but nothing of
Scallop's gives one, so on its ground every corner is asked as above.

## Later: the bent-edge exception taken out (2026-11-24)

Nothing gave the march an `along` length any more: both of Scallop's
callers, and the 3D spiral's ground, passed none. So the length, the
exception for a bent edge, its count (`Unfolding::bent`), and the tests
that only held them were taken out, and `march_along` with them. An edge is
as long as the straight line between its two nodes' places, as it was on
every ground already, so no field and no program moved.
