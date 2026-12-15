# 0100 — A model's measures: its smallest corners, its holes and its deepest pocket

**Status:** decided, 2026-12-11, on the brief the owner approved. Built in
camcraft-geom, worked out for each model the first time it is asked for, and
given by the command line in its log and its JSON report, and shown on the
app's model panel. No program moves. · **Milestone:** unreleased

## Question

Choosing a tool comes before anything is generated. A person needs to know
the smallest inside corner a tool from above must get into, which says the
largest tool that leaves no corner uncut, and the deepest pocket, which says
how long the tool must reach. Can camcraft measure them from the model
alone, as it lies in the job, quickly enough to give them whenever a model
is loaded?

## What was known

- Both depend on which way is up. A model may be turned by its job
  ([decision 0099](0099-how-a-model-reads-its-file.md)), so the measures are
  of the model as its job reads its file, seen from above.
- A STEP model comes with exact faces: a fillet is a cylinder, a torus or a
  sphere of a stated radius. An STL model has triangles only. Some STEP
  faces come with no exact surface.
- Published ways to read a round from triangles: the angle between two
  triangles across their shared edge and the length across them give a
  radius, `c / (2 sin(θ/2))`; a circle fitted by least squares (Kåsa's fit)
  gives a centre and a radius; how far round a centre the points go tells a
  hole from a corner.
- Published ways to find where water stands on a height map: the priority
  flood (Barnes, Lehman and Mulla, 2014) fills every hollow to its rim in one
  pass. An exact distance transform (Felzenszwalb and Huttenlocher, 2012)
  gives the widest circle that fits in a region.

## The decision

- **`camcraft_geom::measure::measure(body, up, pitch)`** gives a model's
  measures seen with `up` up. The session works them out for each loaded
  model with `up` +Z, as the job reads its file, before any layout, the first
  time they are asked for (`Model::measures`). They are kept with the model.
  A copy placed elsewhere has its own, worked out if asked for.
- **Inside corners between walls**: rounds standing upright, about the tool's
  axis. The smallest radius, where it is, how many have it and how many
  round ones there are. Sharp inside corners, two walls meeting with no round
  between, are counted and one is placed. Only a corner a tool from above
  could reach counts: something of the model above it hides it. A wall whose
  round is no circle, as an oval's, counts at the radius it bends tightest.
- **Inside corners at a wall's foot**: rounds between a wall and the floor,
  the fillet that says a flat, bullnose or ball tool; sharp ones counted. A
  cone or a chamfer, whose slope does not change, is not one.
- **Hollow curves**: a round lying down counts as a wall's foot only where it
  turns from a wall, steeper than about 70°, to a floor, flatter than about
  20°. One that turns less, as a bowl's side does, is a hollow curve. It says
  only how large a round end fits, so it is given apart: a bowl's R55.7 side
  is not called a fillet.
- **Holes**: a bore standing up that goes all the way round, open above, is
  a hole, not a corner. The smallest's diameter, whether it goes through, how
  many holes and how many go through. A blind hole is also a pocket; a hole
  through holds no water.
- **Pockets**: the model's height seen from above on a grid, filled as water
  fills it. The deepest pocket's depth from its rim, where it would
  overflow, to its lowest point; how wide it is, the widest circle that fits
  in its deeper half, which is its narrowest width for a pocket of straight
  sides; where its bottom is; how many pockets there are. And how far the
  lowest point seen from above is below the top, open sides and all.
- **Exact or estimated.** Where every corner and hole was read from an exact
  surface, the measures say so. Otherwise they are estimated from the
  triangles and say that.
- **The grid** is 0.25 mm, made coarser for a model so large that it would
  pass a million columns. A floor and a rim that are flat give the depth
  exactly at any pitch: a column's height is read from the triangle above
  it, not rounded to the grid. A floor that curves gives it within the rise
  of the floor over half a pitch. The width is within one pitch. A width
  within 0.1 mm needs a pitch of 0.1 mm, about six times the time; it was not
  worth it for choosing a tool.
- **Lines a person reads.** `Model::measure_rows` words the measures for
  the model's panel, a short label and a value for each, in the job's unit,
  and the command line logs the same rows as lines, label and value joined
  by a colon (`Model::measure_lines`). Each says only what helps choose a
  tool. A figure estimated from triangles says "about". Places stay in the
  JSON report. The labels were made short when the panel came, so a row
  reads beside the panel's others: *Tightest wall corner*, *Floor corners*.
- **Lazily, not with the load.** A job opens no slower: the command line
  works them out when it logs them, after the models are loaded, and the app
  when its panel asks, on the worker's thread, never the window's.

## Proposed, not built

- **An open slot** holds no water, so it is no pocket. Its width shows only
  in its wall corners. A later step could read the narrowest slot from the
  distance transform of what lies below the top, open sides and all, as the
  pockets' width is read.
- **No overlap check** for models laid in a layout was built; the owner is
  asked.

## Measured

On the repository's parts, at 0.25 mm, release build, on this PC with other
jobs beside it. Each STEP part was also measured as an STL of it would read,
its triangles alone.

| part | inside corners between walls | at a wall's foot | smallest hole | deepest pocket | time |
|---|---|---|---|---|---|
| ops_block | R6, 4 of 4 | 4 sharp | 6 mm, 3 holes, none through | 12 mm deep | 24 ms |
| ops_2d | R4, 4 of 8; 1 sharp | 9 sharp | 14 mm, 3 holes, 1 through | 10 mm deep, 7 pockets | 48 ms |
| ops_3d | R5; 3 sharp | R4 | none | 10 mm deep, 20 mm wide | 17 ms |
| rail_guide | R2.54, 16 | none | 3.175 mm, 4, all through | none | 25 ms |
| sled_base | R2.54, 44 | R1.27 | 3.175 mm, 12, all through | none | 168 ms |
| bowl_01 | none | none; its side a hollow curve of R55.7 | none | 20 mm deep, 298 mm wide | 471 ms |
| dish (STL) | none | 1 sharp | none | 10 mm deep, 25 mm wide | 9 ms |
| cone_point | none | none | none | none | 1 ms |

- **Time:** under half a second a part on every part; the largest, the bowl,
  is made coarser by the cap.
- **STL estimate:** where it found a corner or hole, within 0.1 % of the exact
  radius on every part. It found fewer of the smallest fillets at a wall's
  foot where a round's triangles are few: the sled's R1.27 feet are not
  found from its triangles. The figures say "estimated" there.
- **Pitch:** depths are the same at 0.25 and 0.5 mm on every part; widths are
  within one pitch.

## Alternatives set aside

- **With the load**: it would add up to half a second to opening a job with a
  large model, for a figure not always looked at.
- **A finer grid for the width**: six times the time for a tenth of a
  millimetre that does not change which tool is chosen.
- **The deepest point below the top as the pocket's depth**: an open side or
  a step makes it deeper than any pocket a tool must reach into. Both are
  given.
