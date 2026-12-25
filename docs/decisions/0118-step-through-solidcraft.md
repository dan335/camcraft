# 0118 — STEP read and meshed by SolidCraft's kernel (solidcore)

**Status:** decided by the owner, 2026-12-17; built on branch
`solidcore-import`. It replaces ogeom as the STEP backend of
[decision 0001](0001-step-backend.md), whose rule that no camcraft binary
links LGPL code stands. Held programs of STEP parts moved; see Programs.
· **Milestone:** unreleased

## Question

camcraft read STEP with ogeom 0.11.5, the last of its releases under MIT or
Apache-2.0 (0001, Since). From 0.12 ogeom is LGPL, so camcraft could take no
fix of it, and on real parts it was failing: an edge drawn as a 13.7 mm chord
across an S-bend, faces with holes in their meshes, and two of a user's parts
refused at every tolerance. What should read and mesh STEP files instead?

## Decision

SolidCraft's kernel, `solidcore`, an Apache-2.0 port of SMLib, from the SolidCraft repository (MIT or Apache-2.0), which is worked
on every day and whose makers fix what is reported. Its STEP reader reads each
solid and surface model into a B-rep record in millimetres, its product-tree
reader places each part where the file puts it, and its planner meshes each
solid, the faces either side of an edge drawn to the very same points along
it. Its `backend-occt` feature, which builds an LGPL library, stays off, and
`cargo tree` shows no `occt` package in the build.

Nothing the kernel says of its own mesh is taken on trust. camcraft measures
every face itself (`camcraft_import::measure`), as it measured ogeom's, and
checks the whole mesh against the file's text (`step-check`) as before.

## Why

A trial (branch `kernel-trial`) read every STEP fixture and step-conformance's
corpus, 41 files, at 0.0127 and 0.0025 mm with both kernels, and the user's
two parts ogeom refuses. solidcore read every file; volumes agreed with
ogeom's to 3e-4 of the part. Its defects were measured and filed upstream,
and are the reason camcraft keeps measuring for itself (Known limits).

On the branch, through camcraft's import with every check (both kernels, the
same files and tolerances, on this PC):

- **What reads.** Everything ogeom read still reads, with the same faces, the
  same numbers and the same exact surfaces, but for the faces listed under
  Differences. The user's two parts, refused by ogeom at both tolerances,
  read at both. `bowl_01` at 0.0025 is refused, as the kernel's limit
  (Known limits); ogeom read it. `freeform_panel` is refused by both.
- **Volume.** Within 0.03 percent of ogeom's on every file both read.
- **Triangles.** On analytic parts the planner lays a grid over each face
  where ogeom laid a fan: cylinders and cones are laid again from their
  boundaries, as they were on ogeom (`camcraft_import::ruled`), and planes
  carry more points than they need. Most parts come out with 1.3 to 1.8 times
  ogeom's triangles; `sled_base`, the bowl, the domes, the torus and the
  spline cylinder with fewer; a cone to a point, which `ruled` cannot unroll
  past its apex, with 17 times (4,218 where 255).
- **Time.** On the fixtures, reading at 0.0127 takes 0.01 to 0.6 s, as with
  ogeom, and `sled_base` at 0.0025 1.3 s, as with ogeom. Large flat parts with
  many holes take two to three times ogeom's time: a plate with 900 holes,
  1.0 s with ogeom and 3.0 to 3.4 s now at 0.0127, 4.8 s and 8.3 to 8.5 s at
  0.0025 (two runs each, on this PC beside other work). The kernel takes
  1.2 s of that to read the file, building each edge's curve on its faces for
  2,724 edges, more than ogeom's whole import; the rest is camcraft's own
  measuring, which runs face by face on every core. The bowl at 0.0127,
  which took the trial 298 s to measure, takes 1.5 s: the trial searched the
  whole surface for every point, where a point is now projected from its
  neighbour's foot first and searched for only when that lands further off
  than the tolerance.

## What camcraft checks

Kept, as on ogeom:

- **Every curved face lies on its surface.** Every triangle's middle and every
  side's middle is projected onto the file's surface for the face, a B-spline
  or a revolution as much as a cylinder, and the import is refused past the
  tolerance. A point is projected from parameters near its foot: the
  planner's own where they put the point on the surface, else carried across
  the mesh from point to point; one that lands further off than the tolerance
  is looked for over the whole surface before it counts.
- **A face finer than its file** is refused as `StepError::FinerThanFile` where
  the file's own edges round it stand further off its surface than the
  tolerance and within the accuracy the file states.
- **The checks against the file's text** (`step-check`): the face count, a
  triangle on every face, nothing outside the file's own geometry, the mesh
  reaching every vertex, every face on a plane, cylinder, cone, sphere or
  torus on the surface the text states.
- **Faces' copies of a point within 1e-9 mm are one**, and triangles of no area
  are dropped in the weld.

Added:

- **Every face meets its edges.** The face's rim must lie within the tolerance
  of the file's edges round it, at the quarter points and middle of each side,
  and each edge, drawn to a sixteenth of the tolerance, within the tolerance of
  the rim. A face filled straight across a notch lies on its plane and inside
  every box; only the second way sees it. A seam the face runs twice is left
  out of the second way, since no rim runs along it.
- **A face the kernel will not mesh, or only fills for a picture** (its
  `unmeshed` and `lenient`), is refused with its reason.
- **A solid's mesh closes.** After the weld, every side of a solid's triangles
  must be shared by exactly two of them, or the import is refused as
  `StepError::Open`, naming the face: a side one triangle has is the edge of
  a hole a tool drops through, however small. A solid is anything the file
  states as closed (a solid, a closed shell, a surface model of closed shells)
  or the kernel finds closed; only an open shell as the file states it may
  have a rim. This is what makes the edge check's one allowance safe: a rim
  side that leaves the face's edges is taken there for a cut along a seam,
  and a cut left open anywhere else is a hole, refused here. Every fixture,
  corpus file and the two parts of users' measured close as they come;
  `bowl_01`, whose file states an open shell, is the one mesh with a rim, its
  hole 1e-5 mm across on its axis.
- **Nothing passes unmeasured.** A face with edges that are no seams but no
  rim along them, an edge drawn as no line, a face edge whose curve does not
  draw, and a point or distance that is no number are each refused, where a
  maximum would have passed over a NaN or an empty list measured nothing.
  A face with no edges, as a whole sphere, or only seams, has none to meet.
- **The kernel's limit is said plainly.** Where the planner stopped short of
  the tolerance on a face at a bound of its own (`over_tolerance` with `caps`)
  and camcraft measures the face past the tolerance, the import is refused as
  `StepError::KernelLimit`: which face, how close the kernel got, and that a
  coarser tolerance reads it. A session names the machining tolerance that
  does, as it does for a file finer than its accuracy.
- **Every plane's points are measured, then lie on it exactly.** Each point
  of a face on a plane is measured against the plane, and the face refused
  past the tolerance; only then is it put onto the plane as below. The
  planner works a plane's points out to rounding, a few 1e-15 mm above and
  below it, where ogeom's lay on it. Contour slices the part at a flat's height, and on `grain-walls` drew a
  ring wandering over a pocket's floor, crossing it wherever a point lay a
  rounding above, and left stock on the pocket's wall. So a point within
  1e-9 mm of its face's plane is put onto it, and where faces share a point
  a plane's copy is the one the others take: every point of a level face is
  at its very height. A rim the file draws further off its plane stays on the
  rim.

## Faces, edges and exact shapes

Faces are numbered as before: by body in the order the file is meshed, each
body's faces in the order the file lists them, which the kernel's record
keeps. On every fixture and corpus file, at both tolerances, every face has
the same number, and the same box to within the tolerance, under both
kernels, so saved picks find every face and edge by its number as before.

Each face's surface and each edge's curves come from the kernel's record of
the file, placed where the product tree puts the body. Which way is out of a
face is the natural normal of the surface it is parameterised on, turned round
where its shell uses it the other way, as the record states.

### Differences

- **Splines the kernel knows the shape of.** The kernel's reader recognises a
  B-spline face that is exactly a cylinder, sphere, torus or surface of
  revolution, and keeps its spline form beside it. Such a face is now that
  shape, where it was a B-spline: one face of `ops_3d` and two of
  `sled_base` are surfaces of revolution (still `Other`, as a B-spline was),
  and the corpus's spline cylinder, dome and torus are a cylinder, a sphere
  and a torus.
- **A loose plane.** `round_edge_loose_fit`'s top face is bounded by a circle
  the file raises 0.006 mm off its plane. ogeom fanned the face from that
  circle, all of it 0.006 mm up; solidcore keeps the inside on the plane, a
  dish 0.006 mm deep, which the topology does not fit as a plane. The mesh is
  within the tolerance either way.
- **The bowl's hole.** The circle 4.7e-6 mm across that `bowl_01` leaves open
  is drawn as a square, so its hole is four open edges where it was one. The
  file states the bowl as an open shell, so it may be open.
- **A part the file places mirrored** keeps its outside out: its triangles are
  wound out of it and each exact shape's normal and side are the mirror of the
  part's, as a test of `ops_2d` placed by a mirroring operator shows.
- **No triangles of no area** on `ops_2d` and `ops_3d`, where ogeom gave five.
- **The bowl's hollow curve.** A model's measures estimate a round with no
  exact shape from its triangles' folds. The bowl's side is tightest at a
  radius of 28.04 mm, measured along the file's own profile; it is now said
  as about 28.01 mm, where ogeom's mesh gave about 55.7.

## Programs

Every held program of a STEP part was posted from main and from the branch
and compared with `camcraft compare` (the branch's run, main's program, the
stock before the operation as the branch leaves it): the stock each leaves,
gouges, rapid contacts, moves, plunges and time. No program gouges or meets
the stock at a rapid on either side, every setup passes its checks, and the
tallest stock each setup leaves on the part is the same to 0.01 mm. Eleven
of the fourteen STEP jobs move; STL jobs do not. What moves, and why:

- **By the mesh, within the tolerance.** Most programs: the stock they leave
  differs by a few thousandths of a millimetre where it differs at all, and a
  point on a coordinate's last place is rounded the other way.
- **Where a profile starts.** A profile's ring is the outline of the picked
  faces' triangles, and starts where that outline does, unless that is a
  corner. The outline is the same; its triangles are not, so the entry and the
  tabs along it are elsewhere on `passes`' tabbed profile, `two-sides`' cut
  out and `sheet`'s cut out.
- **Fewer points on the same path.** `rail-jig`'s rough has 31 percent fewer
  moves over the same path, its fed length, time and stock removed agreeing
  to 0.003 percent; `v-bit-avoid`'s rough has 7 percent fewer, its fed
  length within 0.1 percent and 4 s of 5 minutes quicker.
- **A crown with no top.** Roughing takes a level at a dome's crown only
  where the mesh happens to have a triangle within half a degree of level
  there (decision 0044, still open). On `passes`' pocket the planner draws
  the dome's crown with none, so pocket clearing leaves 1.5 mm over it that
  it took off before, and the pulled parallel pass after it stays up to
  1.5 mm higher over it. The finishing passes after them leave the same
  part.

The slow regression tests on the example parts move the same way, and are
recorded anew: the 2D adaptive and the finishes that keep clear of
`ops_3d`'s dome lift once or twice more or fewer round the dome and along the
pocket's edge, the lifts short and in the same places, and feed and leave
within 0.8 percent.

They also found a fault in ramp that the new mesh brought out. Ramp pulls a
lap's points onto the part, adds points where a chord strays, works each
point's height out again along the longer lap, and pulls each again across
the lap at its new height. Where the two fillets of `ops_3d`'s pocket floor
meet in a mitre, the lap goes into the corner, and the corner's two points,
lowered about 0.017 mm, could not be cleared by any move across the lap: the
part lay ahead of them too. They were left where they were, 0.005 mm past
the 0.010 mm tolerance into the part (CC112). The mesh is right there: the
tool dropped on its triangles stands where it does on the two cylinders, to
0.0003 mm. A point that cannot be pulled again is now raised to where the
tool clears the part, never higher than where it was first pulled. No held
program moves by it.

## The pin, and how it moves

A git dependency on `https://github.com/tangency-labs/solidcraft` at one
commit (`rev` in the workspace `Cargo.toml`), seven of its crates named. A new
commit is taken like any other change: the import tests, the comparison of
every fixture and corpus file, and the held programs say whether it moves
anything, and a move is recorded with its reason. The crates are Apache-2.0
(solidcore) and MIT or Apache-2.0 (SolidCraft's); their notices are in
`NOTICE`.

Building the kernel adds about 28 minutes to a clean debug build of the app on
this PC beside other work, nearly all of it one crate, `solidcore-kernel`; a
build that has it already pays nothing more.

## Known limits

- **A face filled across a notch** (tangency-labs/solidcraft#34644):
  `freeform_panel`'s plane face is filled straight across, 29 mm off its
  edges. The kernel names it lenient and camcraft refuses it.
- **Fine tolerances on large rounds** (tangency-labs/solidcraft#34645): the
  planner bounds the points it gives a face. The first pin stopped
  `bowl_01`'s revolved face at 0.0153 mm when 0.0025 was asked. Since the pin
  to release 0.71.0 it reads there, 0.0015 mm off. A face still stopped short
  of the tolerance is refused as `KernelLimit`.
- **Triangles of no area.** On a user's part at 0.0127 mm, 22 percent of the
  kernel's triangles, about 80,000, have two corners at one point; at 0.0025
  none do. The weld drops them and the part stays closed; the report counts
  them.

## The pin of 2026-12-25: release 0.71.0

Commit `7b56a826`, taken with no change to the import and no crate new to the
build. `scripts/kernel-compare.sh` laid the old pin beside it over 33 public
files. At 0.0125 mm, 18 meshes are the same to the bit and 14 moved, their
triangles by 6.4 percent at most. How far faces stand off their surfaces and
stray from their edges is unchanged, and no face or edge has another number,
so saved picks hold.

Four held programs move, compared with the old pin's:

- `rail-jig`'s rough by up to 0.007 mm, with one point fewer, and its finish
  by up to 0.003 mm. The largest difference in the stock they leave is one
  column 0.167 mm wide beside a wall, 42 mm high in the rough.
- `two-sides`'s cut-out starts 0.2 mm further along the same outline.
- `sheet`'s cut-out starts 0.02 mm further along, and one rounded slot end is
  two arcs where it was short lines between arcs.

None cuts into the part, and each removes the same stock as before.

## Revisit

When the planner meshes planes and ruled faces without the inner
grid, measure `ruled` and delete it if it no longer saves anything.
