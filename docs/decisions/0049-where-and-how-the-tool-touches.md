# 0049 — Where and how the tool touches

**Status:** decided, 2026-11-22 · **Milestone:** 0.12

## Question

The only question the engine could ask of the part was a drop straight down,
and it answered with a height: no point of contact, no normal, no face. So
slopes are worked out by differences of drops a ten-thousandth of a millimetre
apart, which sheet the tool is on is guessed from those, a tool beside an
upright wall is placed by a sixteen-way search of drops and the nearest point
of the part to its widest circle, and level work is built from shadows grown
in bands. Work now under way needs the real thing: Scallop's ground down a wall
and below where the tool leaves the part needs "the tool moved level at this
height until it touches: where, and against what". What should the question
be, and can it be answered exactly?

## What was found

The gouge check's own result carries it
([decision 0045](0045-a-gouge-check-on-the-part-itself.md)). With the tool's
shank running on up, the places its tip can be while it meets one triangle `T`
are `T ⊕ (−K)`, a convex set for a convex tool, and the drop onto `T` is that
set's upper boundary: concave in where the tool is seen from above. Its point
of contact is where the drop's maximum over the triangle is reached, which each
shape's drop already finds, feature by feature; its normal is the set's
outward normal there. Along a straight move the drop less the tip's height is
concave in how far along it is, so the stretch where the tool touches one
triangle is an interval, and where the move first touches the part is the
least, over the triangles, of the near ends of theirs.

## Decision

**The plain drop stays as it is, and the contact drop walks beside it.**
Each shape's contact walk tries the same candidates as its drop, face, edges
and corners, in the same order and by the same arithmetic, and keeps where
each touches as well. Written once over both, with where each touches left
unworked where only the height is kept, the plain drop came out a fifth slower,
so it is left as it was, and a test holds the two to the same height, exactly,
on random triangles and places for every kind of tool, as it is, grown by
stock to leave and shrunk by a tolerance.

**A contact says how it touches** (`cutter::contact::Contact`): the tip's
height; the point of the triangle touched; which of its face, an edge or a
corner that is (a face's point on its rim is the edge or corner it is on); its
kind, the tool resting on the part by its profile, which holds it up, or
meeting it with its upright side, which only stops it going sideways; and the
normal of the surface the tip moves on there, a unit vector pointing away from
the part: the plane the tool and the part both lie against. Where either is
smooth at the contact that plane is unique: on a face, the face's normal;
where the tool is smooth, the tool's own normal at the contact,
`(−h′(d) u, 1)` made a unit, with `h` its profile, `d` the contact's distance
from its axis and `u` the way to it from the axis seen from above, and
`(−u, 0)` where the profile stands upright.

**Where both are sharp, the plane nearest level** of those both lie against,
the least slope of the set's normals there, and so a limit of the smooth cases
round it:

- a crease circle of the tool (a flat mill's rim, a cone's tip circle or the
  top of its flank) on an edge: the set there is a circle swept along a line,
  which is smooth, so the normal is square to both, the edge's direction
  crossed with the circle's; where the two are one direction, a level edge
  tangent to the circle, the slope of the tool's face just inside the crease,
  the side where the tool goes on touching (level for a flat's rim, as it rests
  on the edge by its face);
- a crease circle on a corner: the slope of the face just inside it, as above;
- a sharp cone's tip on an edge: up, made square to the edge; on a corner,
  straight up.

A bullnose with a corner and a ball are smooth everywhere, their corner meeting
the upright side tangent. A tool grown or shrunk has the shape it is grown or
shrunk to.

**The drop says what holds the tool** (`DropCutter::contact_at`,
`Seat::contact_at`): the height `drop_at` gives, the triangle holding the tool
and its contact, and, where another triangle holds it there to rounding at a
place more than a ten-thousandth of a micron away, that it is held twice, a
crease, with both contacts. Two triangles of one face sharing the line the
tool rests on hold it at one place, not two. Over a part in groups each holder
says its group and whether it is machined. The height is the highest found
where the plain drop stops looking, so it is the plain drop's exactly; what
holds the tool is looked for on past that, as far as anything could hold it to
rounding. The plain drop is untouched.

**First touch along a straight move** (`cutter::keep_out::Sweep::first_touch`):
the tool's tip moved straight from `a` towards `b`, level or not, and how far
along it first touches the part, with its contact there; or that it never
does; or that it starts already in it. For each triangle the index offers
(the same candidates and bounds as the gouge check's, `keep_out::exact`, by
the same code), the drop on it less the tip's height is concave along the
move: a point touching is found by the gouge check's bounded search, the near
end of the interval is bracketed between the move's start and it and closed in
on by halving, and each later triangle is asked only of the stretch before the
nearest touch so far. Every triangle touched at once there is kept. Where the
tip is at the drop's height there, the tool rests on the part, and the contact
is the drop's. Where it comes against the part from the side, the drop leaps
from nothing under the tool to above the tip at the edge of its reach: the
tool is touching there, not in, so "in" is judged by the tool shrunk by a
hair, not by the drop, and the contact is the point of the triangle nearest
the axis seen from above, at the tool's full radius, as low as its upright side
reaches on it, its normal level from there towards the axis. Against an
upright face the touch is along a line: the contact is its low end, and says
how far up the line runs. Of several triangles touched at once, the one the
tool rests on, or else the lowest its side meets.

**First entry along a straight move** (`Sweep::first_entry`, 2026-11-23):
the tool's tip moved straight from `a` towards `b`, and how far along the part
first rises above it, what it merely stands on left out; or that it never
does; or that it starts already in it. It is the first touch's search with
one change: a triangle is entered where its own drop stands more than a hair
above the tip (`ABOVE`, 1e-10 mm), not where it reaches the tip. Every triangle
the index offers is asked, at any height; nothing is filtered by how high a
triangle is, so a face rising above the level from below it is found where it
does. The share given is the last place found not in, the near end of the
halving's bracket: where the drop rises smoothly that is the entry to
rounding, and where it leaps, at the edge of the tool's reach, the tool there
touches with its side and is clear, while a hair on it is in. Of several
triangles entered at once, the one the tool rests on, or else the lowest its
side meets, as for a first touch.

*Why the first touch was not it.* The first touch counts the tool standing on
the part as touching it, which is what a gouge check wants and what a pull
onto a wall at a level does not: along a floor at the level the tool touches
at once, everywhere (reader 2 below). Leaving out the triangles no higher
than the level, tried as an experiment, shapes the first touch to one reader
and still asks a triangle's top, not its drop. The hair is measured, not
chosen: on some 470 level moves of real jobs, checked against looking along
the move a ten-thousandth of a millimetre apart, the entry at 1e-10 and at
1e-9 agreed with the looking everywhere, to its spacing; the drop onto a
level face at the level rounded to as much as 1.05e-12 above it there, on the
router jig, so a hair of nought or of 1e-12 enters a floor at the level. On
made-up floors a ball's or a bullnose's drop onto a level triangle rounds a
few parts in 1e15 above the level, a flat's and a cone's never; along a
floor of a hundred and sixty triangles towards a wall, a ball moved at the
floor's level starts in it at a hair of nought on six moves of forty, and
goes in at the wall on all forty at 1e-12 and at 1e-10 (the tests). Nothing
read it when it was written; it has readers since ("Who reads it now").

**Nothing read the new answers when they were written.** No program moved: the four golden jobs
hold on both platforms. The first three readers of the survey below were
tried and left out ("Who reads it now").

## What it costs

On `ops_3d`'s part, 64 526 triangles, with a 6 mm ball, in release on one
thread: the plain drop takes 59.7 µs, as before, the contact drop 83 µs, 1.4
times as long, the most of it the triangles it goes on looking at to find
what holds the tool to rounding; of 90 000 drops over the part, 432 are held
twice. A level first touch across the whole part at half its height, 20 mm
of move past each side, takes 1.1 ms, and all 200 of them touched it.

## Who would read it

Every place that works out today, by other means, what these answer, and what
would read the contact instead, simplest and most unblocking first:

1. **`strategy::slope::cl_slope`**, drops half a pitch either side, the slope
   that `slope_from` and `slope_to` keep a stretch by, for Contour, Ramp and
   the projected finishes (Project, Morph, Spiral, Radial, Morphed Spiral):
   the slope of the contact's normal at the stretch's middle, the steeper of
   the two where the tool is held twice. Default jobs measure nothing, so they
   do not move; with a slope range the stretches move near edges and creases,
   where a difference over half the tool's radius smooths what the normal does
   not.
2. **Waterline's `Puller::onto` and `between`, and Ramp's `onto_far`,
   `onto_either` and `onto_at_heights`**, halving drops at a level to where the
   tool stops touching, to a fiftieth of the tolerance: a level first touch
   along the same line, exact, with its kind and the wall's normal. Contour,
   Ramp, the rings of a finish's steep walls and below its reach, and Scallop's
   blend read it. Points move by under a fiftieth of the tolerance.
3. **Pencil's sheets** (`Probe::sheet`), five drops a ten-thousandth of a
   millimetre apart and up to four nudges off a crease for the way a sheet
   faces, at every node and every halving of `locate`: the contact's normal,
   and where the tool is held twice both normals at once, the angle between
   them the bitangency itself, with no nudging. A cliff, a wall the drop does
   not see, still needs its height test, or a level first touch's side contact
   and the wall's normal. Line points move under the tolerance; lines could
   come or go only where the angle sits on the bitangency; much faster.
4. **`Seat::upright_toward` and `Seat::beside`**, a sixteen-way ring of drops
   and thirty halvings of the angle for the way to a wall, then the part's
   nearest point to the tool's widest circle, for whether Scallop's ground ends
   at a wall's foot or its top. Gone with the grid cut: Scallop's ground is the
   surface the tool's tip rides, cut where it ends (`f9dd83f`), which asked
   them nothing, and the two were deleted with no reader left.
5. **The linker's `part_above` and `off_part`, and the finishes' `covered`**,
   the part sampled every half a radius along a link with a slimmer tool, and
   "below where it would rest" standing for the side: a level first touch with
   the slim seat, and the contact's kind. Links could change in close cases.
6. **`by_an_edge`**, the thirty-degree fold between triangles holding the tool
   that says Scallop's tool is rolling over an edge: the contact's edge or
   corner tells where, but not the fold, since both triangles of a convex edge
   touch at one place, so this needs the triangle across the edge too.
   Scallop's ground could move where the rule shifts.
7. **`Seat::rest_at`, `machines` and `avoids`**, which group holds the tool, to
   a tolerance, by grown drops: the holder's group, once it is settled what
   "machined within the tolerance" is to mean beside an exact holder.
8. **Parallel's `Line::refine`** halving to half a tolerance to find a wall: a
   first touch along the span at its low end's height finds its foot exactly.
   Where passes break would move, in Parallel, the patterns and the linker's
   links over the part.
9. **`steep_band`'s slope of the grid of drops**, the ground a finish leaves to
   rings: a contact normal per node would not see the leap at a wall's top, so
   this needs both; the band moves a lot.
10. **`LevelReach`'s bands**, the shadow grown band by band at half a tolerance
    a band: an exact level slice, traced where a level first touch begins. The
    finishes' rings are pulled onto the part already, so they move little; the
    clearing strategies' boundaries, which it is, move by up to half the
    tolerance. The largest.

Left as they are: the holder's and the helix's circles of looks, which are
clearance, not contact; the chamfer side's probe with a hair-wide tool; and
the slope limits measured on the model's own faces (flats, tops,
`CREASE_DEGREES` on the mesh), or on the path itself (`PLUNGE_RATIO` on cut
steps).

## Who reads it now

Since 2026-11-23: the surface of places the tool's tip can be places each
level vertex by the first entry and says what holds the tool there by it
(`Sweep::first_entry_held`, decision 0050); laying Scallop's rings and the
3D spiral on the part finds a point round a wall by it
(`strategy::ground::guided`); and the ground's classes read what holds the
tool at a drop (`Seat::rest_in`). None of these is among the survey's
readers below, which were the first readers looked for. The first three of the survey were each written in, the old
means taken out, measured against the programs before (2026-11-23), and taken
back out: none asks quite what the contact answers. The four golden jobs, a
job setting slope ranges on Contour, Spiral and Radial on `ops_3d` and
`ops_block`, and one of six Pencils on `ops_3d`, `ops_block` and the hinge
jig were posted before and after; a program's cut points were measured
against the old path, point to nearest point, both ways.

1. **`cl_slope`, left out.** It asks how steep the surface the tip rides is
   at the middle of each piece of a line, from four drops half a pitch
   away. Read from the contact's normal there, the steeper of two where the
   tool is held twice, the golden jobs did not move, as no slope range is set
   in them; with one, stretches broke up. Contour kept to 30° to 90° on the
   block: with a 6 mm flat, 34 passes became 80 and 16 lifts 80, the ring
   round its outside broken in four at every level, at its rounded corners;
   with a 6 mm ball, 36 passes became 26, most of the rings round the pockets
   lost. On `ops_3d` kept to 30° to 80°,
   34 passes became 80 and 20 lifts 70; a Spiral kept under 30°, 2 lifts 5.
   A Contour ring runs round where the drop leaps, against a wall the drop
   does not see; on the clear side of the leap the drop rests the tool on
   what is below, the floor, or a flat on a top edge by its face, and that
   normal is level, where the difference across the leap says upright. How
   steep the wall a ring runs round is, is a level first touch's question, its
   side contact's level normal, not a drop's; a pass over the part crosses
   the same leaps, which a difference across half a pitch sees and a normal at
   one point never does.
2. **Waterline's `Puller` and Ramp's pulls, left out.** They ask, along a line
   at a level, where the tool at that level goes into the part: where a drop
   comes to rest above it, strictly. Read as a level first touch along the same
   line, 11 of the 28 golden programs moved: Contour's points on `ops_3d` up
   to 0.84 mm from where they were (and `passes`'s two Contours), Scallop on
   `ops_3d`, which reads the `Puller` where it blends, one more lift (2 to 3),
   the rail jig's finish 77 lifts to 79, and Parallel, Spiral, Radial and
   Morphed Spiral through their rings round steep walls, up to 3.1 mm on
   `ops_3d`'s Parallel. Every check and warning was the same, and the jobs
   took 5 to 9 % less time, on one run each. The first touch counts the tool resting on the
   part at the level as touching it, and Contour puts a level at every flat
   face's height: there every point of a ring touches the floor where it
   stands, and is left where the level's region put it, up to its reach off
   the wall, 0.3 mm round the dome's foot. The `Puller` asks where the tool
   meets the part above the level, which a triangle no higher than the level
   never answers. Asked so, the triangles no higher than the level left out
   of a level move (tried, not kept, as it shapes the first touch to the
   reader), `ops_3d`'s Contour comes within 0.02 mm of where it was, 99 % of
   its points within 0.0014 mm, its lifts the same; but Scallop still lifts
   once more, a choice between two mirror-image ways across the part flipping,
   `ops_3d`'s Parallel still moves up to 3.1 mm round the dome's side, and the
   rail jig's finish up to 2.9 mm.
3. **Pencil's sheets, left out.** `Probe::sheet` asks which sheet the tool
   rests on at a point and which way it faces, from five drops a
   ten-thousandth of a millimetre apart, nudged off a crease. Read as the
   contact's normal, the Pencil job took 6.0 s where it took 10.8 (the middle
   of three runs), and its 6 mm ball's and bullnose's lines kept within
   0.008 mm, but a 6 mm flat's line on `ops_3d` moved up to 0.17 mm across
   itself at a tolerance of 0.02, a 3 mm ball's passes beside its lines
   0.3 mm, one broken in two (32 passes to 33), and a 6 mm ball's line on the
   block ended 0.9 mm short. Asked side by side on `ops_3d`, the two normals
   differ by more than half a degree at 767 of the places a sheet is asked
   for: most by 55° to 90°, on a crease or at the edge of a leap, where the
   drops a ten-thousandth apart see the sheet beyond and the contact gives
   the holder's own (at the dome's foot the dome's 58° and the floor's level;
   a flat on the pocket's top edge nearly upright from the leap, and level);
   about 180 by one to three degrees on steep faces, where the contact gives
   the face's own normal (why the differences are off there was not found).
   Where two sheets meet near the bitangency angle, such differences change
   which side of a line a point is judged on, so a line is found elsewhere,
   not a hair off.

What the survey had wrong: reader 1 is moved most not by the smoothing of a
difference but by the leaps, which a normal never sees; reader 2's points do
not move under a fiftieth of the tolerance while a level lies on a flat; and
reader 3 is much faster, as it said, but its lines move past the tolerance.

## Still open

- A first touch whose bounded search at one triangle does not settle in its
  four hundred looks takes the bound, which may call a touch earlier than it
  is; the gouge check's same search never did on the jobs measured
  ([decision 0045](0045-a-gouge-check-on-the-part-itself.md)).
- An arc is not asked: a first touch is along a straight move.
- What Waterline's and Ramp's pulls ask, where the part first rises above
  the level, is answered (the first entry), and not yet read by them; nor is
  Contour's slope range read from it, the side contact's normal where a ring
  runs round a wall the drop does not see.
- A tool that is not convex would need its drop split into convex pieces
  first; camcraft has none.

## Later: the first touch taken out (2026-11-24)

The first touch along a straight move (`Sweep::first_touch`) was kept for
the readers above, and none of them read it: the three tried were taken
back out, and the readers it has since all ask the first entry. Kept with
no reader it was only read by its own tests, so it was taken out, its
search with it. The first entry is still the first touch's search with the
one change described above, and the tests that pushed a tool against a
wall, past a corner and along ops_3d's wall now ask it, with the same
answers. Its dense sampling test stands for the first touch's. A reader
that wants a touch, the tool standing on the part counted, takes the
search back from the history.
