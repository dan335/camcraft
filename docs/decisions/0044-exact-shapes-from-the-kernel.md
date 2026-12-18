# 0044 — The kernel's exact shapes, carried into the topology in three stages

**Status:** decided, 2026-11-21; stages 1, 2 and 3 done. Since 2026-12-17 the
shapes are SolidCraft's kernel's, read from its record of the file, where they
were ogeom's ([decision 0118](0118-step-through-solidcraft.md)); what follows
says ogeom where it was built on it. · **Milestone:** 0.12

## Question

A STEP file says what each face is (a plane, a cylinder, a cone, a sphere, a
torus, a B-spline) and what each edge is (a line, a circle, an ellipse, a
spline). The import kept a triangle mesh and one face number a triangle and
dropped the rest, so everything after it guessed the shapes back from the
triangles: `camcraft_geom::topology` knows a face only as `Plane` or `Curved`
and an edge as `Line`, `Circle` (a least-squares fit through at least five
mesh points) or `Curve`. Holes, bores, threads, level arcs and flats all read
those guesses. A tapered wall is `Curved`, an arc drawn in four points is a
`Curve`, an ellipse or a spline is never anything but points, and a hole's
centre is as good as the fit through its rim. How should the exact shapes get
to the code that wants them, without changing what it does while they do?

## What was decided

Three stages, each landing on its own, each proved before the next.

1. **Carry them, read by nothing.** The import collects each face's surface
   and each edge's curves from ogeom and hands them to `Body` as camcraft's
   own types; `FaceKind`, `EdgeKind`, the fit, picks and face and edge
   numbering stay as they are, so every program and saved pick is as before.
2. **Move the readers.** Holes, bores, threads, level circles and arcs, and
   flats read the exact shapes where a body has them, and the fit where it
   does not (STL, a mesh from another kernel, a body stretched by its
   placement). Each reader moves on its own, with its programs' changes
   explained.
3. **Fit only for STL.** With every reader moved, the fit is the STL path's
   alone, and what the exact shapes make possible (tapered walls, ellipses and
   splines followed as themselves) is built on them.

### Stage 1, as built

- **The types are camcraft's.** `camcraft-geom` does not depend on ogeom; the
  shapes cross as `camcraft_geom::topology::exact`'s types. `FaceSurface` is a
  plane (a point and its outward normal), cylinder, cone, sphere or torus with
  their parameters and which way they face (`Facing::Away` from their axis or
  centre, a boss or a dome, or `Toward` it, a bore or a hollow), or
  `Other(OtherSurface)`: a B-spline, a surface of revolution or of extrusion,
  an offset that is none of those. An edge's shape is a list of `EdgeCurve`
  pieces in order along it: a line from a point to a point, an arc of a circle
  (`CircleArc`: centre, axis, radius, start and a signed sweep, `2π` for a
  whole circle), an arc of an ellipse, or `Other` with its kind and ends.
  Axes with no side point the way a fitted circle's normal does: up, or `+Y`,
  or `+X`. They sit beside the fit, as `Face::surface` and `Edge::curves`, so
  `FaceKind` and `EdgeKind` stay `Copy` and every reader of them untouched.
- **Faces.** Each face's surface is ogeom's, unwrapped from a trimmed surface,
  and from an offset one where that is itself a plane, cylinder, cone, sphere
  or torus (`OffsetSurface::analytic`), placed where the face's shape puts it.
  Which way is out is the surface's normal, turned round where the face runs
  against its surface, as ogeom's own measuring takes it, read at the mesh
  point furthest from the axis or centre.
- **Edges: chains matched to the file's edges.** The mesher does not say which
  of the file's edges a mesh point lies on, and an edge of camcraft's topology
  is a chain of mesh sides between two faces that can run along several of the
  file's (two that meet smoothly between the same faces are one chain). So each
  chain is matched: the file's edges it can lie on are those its two faces share
  (by node and placement), or along an open boundary those of its one face that
  no other face has; seams and edges of no length are never candidates. A mesh
  side lies on a candidate if both its ends are within the tessellation
  tolerance of it, measured to the edge drawn at a quarter of that; where
  several qualify, as where two meet, the one nearest the side's middle.
  `ExactShapes::sides` records the curve under every side; a chain's pieces are
  its runs of sides on one curve, and the file's edges on one curve (a circle
  written as two arcs) share it, so they come out one piece. A chain with any
  side on no candidate has no exact shape and the fit stands for it.
- **Placement.** The shapes are kept in the file's coordinates and put where
  the body is placed: under a turn, a move, a mirror and one scale every way
  they move with it; under a scale that differs between directions, which
  turns a circle into an ellipse, the placed body has none, and placed back it
  has them again. The pieces are worked out from the placed chain's own points,
  so they follow however `Body::placed` numbers and orders the edges.
- **Where there is no kernel** (STL, `Body::derived`; a mesh from another
  kernel through `load_step_with`) there are no exact shapes. `native`'s shapes
  go the STEP route and have them.

### What it showed

Over the fourteen committed fixtures at 0.01 mm (the tests in
`crates/camcraft-import/tests/exact.rs` and the survey in
`crates/camcraft-import/src/exact.rs`), the same at 0.05 mm:

| fixture | faces | edges | chains on one edge, the only one | on one of several | on several | on none |
|---|---|---|--:|--:|--:|--:|
| `bowl_01` | plane 3, revolution 2 | circle 5 | 5 | 0 | 0 | 0 |
| `cone_point` | plane 1, cone 1 | circle 1 | 1 | 0 | 0 | 0 |
| `door_handle_guide` | plane 61, cylinder 10, cone 18 | line 179, arc 32, circle 6 | 217 | 0 | 0 | 0 |
| `hinge_jig` | plane 39 | line 76 | 76 | 0 | 0 | 0 |
| `lego_3_pins` | plane 106, cylinder 59, cone 69 | line 204, arc 84, circle 103 | 391 | 0 | 0 | 0 |
| `lego_4x2_01` | plane 34, cylinder 19, cone 23 | line 68, arc 28, circle 33 | 129 | 0 | 0 | 0 |
| `ops_2d` | plane 29, cylinder 12, cone 10 | line 76, arc 27, circle 8 | 111 | 0 | 0 | 0 |
| `ops_3d` | plane 11, cylinder 6, sphere 1, B-spline 1 | line 30, arc 7, circle 1, ellipse 5 | 43 | 0 | 0 | 0 |
| `ops_block` | plane 14, cylinder 7 | line 28, arc 8, circle 6 | 42 | 0 | 0 | 0 |
| `ops_engrave` | plane 22 | line 51 | 51 | 0 | 0 | 0 |
| `rail_guide` | plane 68, cylinder 22, cone 44 | line 204, arc 72, circle 16 | 292 | 0 | 0 | 0 |
| `round_edge` | plane 2, torus 1 | circle 2 | 2 | 0 | 0 | 0 |
| `round_edge_loose_fit` | plane 2, torus 1 | circle 2 | 2 | 0 | 0 | 0 |
| `sled_base` | plane 190, cylinder 75, cone 110, torus 10, B-spline 2 | line 590, arc 228, circle 44, B-spline 2 | 862 | 1 | 0 | 0 |

Every chain was matched, and every one to a single edge of the file: no
fixture writes a circle as two arcs, nor runs two of its edges smoothly into
one chain. Every face on an exact plane is fitted as one, facing the same way,
and every face the fit calls a plane is on an exact one. Every
face on an exact surface lies on the one its file's text states, read without
the kernel, and faces the way its triangles are wound. Where the two
disagree (each held to in `tests/exact.rs`):

- **`ops_3d`, two of the five ellipses.** Its drafted wall meets its floor's
  round in arcs of an ellipse 4.14 by 4 mm turning 15°. At 0.01 mm two of them
  are drawn in five points, which a circle 4.28 mm in radius fits within the
  fit's tolerance, so the fit calls them arcs; at 0.05 mm, in fewer points, it
  calls them curves. Exactly, all five are ellipses.
- **`round_edge_loose_fit`'s top.** Its top circle is raised 0.006 mm off the
  torus, so off the top plane too; the top face's triangles are drawn to the
  circle and lie 0.006 mm above the plane the file states. The fit is a plane
  there, 0.006 mm off the exact one: within the 0.01 mm the file states for
  its geometry, far past the fit's 0.1 µm.
- **`bowl_01`'s hole.** The circle 4.7e-6 mm across that bounds its inner floor
  is a circle exactly; the fit calls it a curve.
- **`ops_3d`'s round.** Its top edge's R8 round is a rational B-spline in the
  file, not a torus, so it is `Other(BSpline)` exactly, as `Curved` in the fit.
- No arc in these fixtures has fewer than five points at 0.01 or 0.05 mm (the
  mesher's angular limit draws a quarter turn in four segments at least), so
  none is missed by the fit for that; a shallower arc on a coarser mesh would be.

Elsewhere the fit is as good as the exact shape on these meshes, whose edge
points lie on the file's curves: every fitted plane lies within 1.7e-11 mm of
the exact one, and every fitted circle's centre and radius within 3.4e-13 mm
of the exact circle's (the tests hold them to 1e-6), its axis within 1e-6 rad.
So stage 2 gains less on these fixtures' holes and rims than on what the fit
cannot say at all.

### Stage 2, as built

Each reader moves on its own commit. Every one reads the exact shape where a
body carries it and the fit where it does not (an STL file, a mesh from
another kernel, a body stretched by its placement), and none changes face or
edge numbering, so a job saved before finds what it picked
(`camcraft-session`'s `saved_picks` test picks every face, edge and round
edge's centre of seven fixtures on the fitted topology and finds each on the
exact one by its number). The shared rule for a circle is `Edge::circle`: the
exact circle where an edge's curves are one arc of one, nothing where they
are anything else, and the fitted circle where they are not carried.

1. **Snapping and describing.** A round edge's centre (`features::snap_point`,
   and so a picked work zero and the view's offered centres) is its exact
   circle's. The view names a face by what it exactly is: "cylinder Ø8.00",
   "90° cone" (the included angle), "sphere Ø20.00", "torus R8.00" (the
   tube's radius), "spline", "revolved", "extruded", else "plane" or
   "curved" as before; and an edge "Ø8.00 circle", "R4.00 arc", "line …
   long", "ellipse 8.28 × 8.00" or "ellipse arc …", "spline … long", else
   "curve … long". The one pick that no longer finds what it did is a centre
   on `ops_3d`'s edges 29 and 32, arcs of an ellipse a circle fits: they have
   no centre now, and such a pick is refused as gone, by name. Every program
   is byte for byte as before.
2. **Holes for drilling.** A hole's rim is its exact circle. It goes down the
   faces below the rim that are cylinders of the rim's axis and radius, where
   the model carries its surfaces, and down any curved face where it does
   not: so a hole written as two half cylinders is one, each half of its rim
   going down its own half of the wall, and a cone, a drill point or a
   countersink below a wall, is not walked through as one. Its bottom is still
   the last rim of the wall, where what closes it, a floor or a drill point,
   begins. Every program is byte for byte as before (the regression jobs'
   holes and both examples).
3. **Bores, circular pockets and threads.** A picked face the model says is a
   cylinder standing upright in the setup is a round wall by the cylinder's
   own axis and radius, a boss where it faces away from its axis and a hole
   where it faces into it; its top and bottom are still its triangles'. A
   cone is refused as a tapered wall by its angle ("face N of 'part' is a
   cone, its wall tapered 15.00° off its axis: only straight walls are cut
   yet"; a test picks a V groove's end on `ops_2d`), a cylinder lying down
   as not upright, anything else as not round.
   Where the model carries no surfaces the wall is read from its circles and
   triangles as before. Every program is byte for byte as before.
4. **Level circles and arcs for 2D cuts.** The circles a 2D area's boundary
   is snapped to (`level_circles`, read by `Ring::snapped`) are the edges that
   are exactly circles or arcs of them, however few points they are drawn in,
   upright in the setup; an arc of an ellipse that a circle fits is none. No
   fixture has an arc drawn in fewer than five points, so this shows in a
   test (an eighth of a rim in three points), not in a program: every program
   is byte for byte as before.
5. **Picked edges as curves** (slot, trace, 2D chamfer, engrave, project and
   morph). An edge carried exactly is followed piece by piece: an arc of a
   circle lying level as one arc about the exact centre, its sweep the exact
   one, a whole turn exactly; an arc of an ellipse, or of a circle that does
   not lie level, as lines through points of it at most half the tolerance
   off it; a line or a spline through the edge's own points. So `ops_3d`'s
   edges 29 and 32, arcs of a circle 4.2785 mm in radius to the fit at
   0.01 mm, are followed as the ellipse, 4.14 by 4 mm, they are. Two programs
   moved: the regression jobs' two morphs of `ops_3d` from the dome's foot to
   the floor's edge, two lines each, a point of one pass beside the dome's
   foot thinned differently, at most 0.05 mm along the pass and 0.002 mm in
   height (the foot is now followed about its exact centre and through
   exactly a whole turn, where the fit's centre and summed turn differ by
   rounding, 1e-13 mm); their recorded figures hold.

### Stage 3, as built

1. **The setup's part knows its faces.** `setup::PartFaces`, built in
   `prepare` where the copies are merged, keeps for every triangle of the
   part its piece (model and copy, as it stands) and its face on that
   model, every face's triangles on every copy, and every face's exact
   surface moved into the setup's frame as the copy stands
   (`FaceSurface::placed`). It is asked `face_of(triangle)`,
   `triangles_of(face)` and `surface(face)` (`Prepared::faces`). Faces of
   different models or copies are different `PartFace`s; a copy whose model
   carries no exact shapes (an STL file, a stretched placement) has its
   faces and no surfaces. What counted each copy's triangles to get back to
   a face, `Prepared::by_face`, now asks it, and so do its three callers:
   surface groups (`run::part_surfaces`), the faces a 2D chamfer's edges do
   not join (`chamfers_picked`, which `run::meant` declares from), and the
   app's tint of faces machined and avoided. No program moved; the golden
   jobs hold on both platforms.
2. **Flats and tops, named apart.** The triangles within half a degree of
   level were doing two jobs under one name. A *flat* is a face that is
   exactly a plane lying level (where the model says nothing, a triangle of a
   face fitted as a plane, as before): Flat clears flats and nothing else,
   and the rings at flats after a finish, and Contour's and Ramp's, are at
   flats only. A *top* is where the part stops rising, which roughing wants
   a level at or it leaves a slab up to a stepdown thick over a crown:
   adaptive's and pocket clearing's flat areas add a level at every flat and
   every top (`Flats::AllAndTops`, `flat_heights_said`). On `ops_3d` the
   flats are Z10 and Z20 and the tops add the dome's crown at Z15, exactly
   the levels the triangles alone gave, so no rough or pocket clearing
   program moved, and the exact planes' heights moved none by rounding.
   What changes for a user: Flat no longer cuts a ring at the top of a dome
   or a crown; adaptive and pocket clearing keep their level there.

   Every program that moved lost the ring at the dome's top, each cut against
   its old one from the same material (`camcraft compare`), with no gouge in
   any and the most left on the part as before. Of the regression jobs on
   `ops_3d`: Flat leaves 253 mm³ on the part where 192, a lift and 37 mm fed
   fewer, because the ring at the dome's top is gone and that job's rough,
   its flat areas off, leaves its slab over the crown (with them on the rough
   takes the crown and Flat leaves nothing there, as the passes job's flat
   does); Ramp at 2 mm a lap leaves 268 for 261, its laps between levels
   spaced without a level at the crown; Parallel (four jobs), Spiral (two)
   and Parallel leaving stock on the floor leave the same, or with the dome
   avoided and no clearance 160 for 169, each feeding 70 to 290 mm less, a
   lift more or fewer where the rings split differently. Of the golden jobs,
   `ops-3d`'s parallel and contour and `passes`' pocket parallels, spiral,
   radial, morphed spiral, flat and contours moved the same way (each 30 to
   320 mm fed fewer, the most left the same, the contour and the band's
   parallel 1 mm³ more), and were recorded anew on both platforms.
   `ops_3d`'s R8 round is a rational B-spline in the file, not a torus: a
   top where its triangles lie level, never a flat, and nothing reads it as
   round.
3. **Rolling over an edge, surveyed and not built.** `cutter::surfaces`'
   `by_an_edge` says a tool rests on a sharp convex edge alone where two of
   the triangles holding it fold further apart than 30° and lie each under
   the other's plane. Its one reader is Scallop's ground (`Seat::rest_in`,
   `strategy::scallop::ground`), which makes such places strips that break
   the ground into zones (decision 0039). The exact answer: two holding
   triangles of different faces whose surfaces meet convexly at the contact
   at more than 30°; two of one face never, a face being smooth inside. With
   `PartFaces` that is one more question of each pair. It would move little
   on these fixtures: a face's own triangles fold at most about the mesher's
   angular limit, 28.6°, so no pair of one face passes 30° today, and the
   pairs it would change are those across an edge whose faces meet within a
   few degrees of 30°, where the triangles' normals stand off the surfaces'
   by half a segment's turn.

### Still open

- **Tops are found only where the mesh happens to have a nearly level
  triangle** on a face that is not a plane, of any kind of surface (a
  sphere, a torus, a spline, an STL's curved face). That is today's rule
  kept, not the true one: a crown whose top is drawn with no triangle within
  half a degree of level gets no level, and one drawn finer may get several.
  The true rule is the part's local highest places, whatever the surface,
  which wants its own measured change and a bound on how many levels a
  rippled surface may add. Exact summits of spheres and tori alone would not
  do: most real parts' crowns are splines, with no closed form here.

## Consequences

- Nothing a program or a pick reads changed in stage 1; the two example jobs
  post the same bytes. In stage 2, only the two morphs above moved.
- A body carries one curve index a feature side of its mesh, beside its
  edges' point lists, and the curves and surfaces themselves.
- Stage 2 starts with what the fit gets wrong or cannot say: tapered walls
  (cones the fit calls curved), ellipses, and circles drawn in too few points,
  then holes, bores and threads by their cylinders, cones and rims, level
  circles and arcs, and flats by their planes.
