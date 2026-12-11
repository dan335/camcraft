# 0096 — Scallop climbs unless asked

**Status:** decided, 2026-12-10, by the owner; built. No held program moves:
a job saved before keeps its meaning. A new scallop cuts otherwise.
· **Milestone:** 0.24.0

## Question

Scallop cut both ways where a job left its direction out
([decision 0009](0009-scallop-distance-field.md)): each closed ring cut
toward the side still to finish, as climbing would have it there, and each
open pass, one a boundary, a slope limit or a face avoided cuts a ring
into, started at whichever end was nearer. In wood that cuts every other
open pass conventional, which can tear the side grain; the owner saw small
chip-out in places inside a bowl finished with a ball bit. The 3D spiral
and contour already climb unless asked. Should scallop?

## What was decided

**A scallop climbs unless asked**, for every material: one default, as the
3D spiral's and contour's are, not one that depends on the stock. *Both
ways* is still offered, for fewer links where the grain does not matter,
and *conventional* as before.

**Climbing means the surface the cutter leaves is made on the side
climbing puts it**: the tool's right as it goes, with the spindle turning
clockwise (a tool turning the other way, the left). There the edge comes to
the surface it makes, pressing its fibres in, which is what a finish in
wood is for, and how the grain's figures read it (`load/grain.rs`,
[decision 0097](0097-cut-by-the-grain.md)). It is judged ring by ring from
the surface under the tool, not from which side is still to finish, nor
from the order the rings are cut in. A ball touches the surface up the
slope from its axis, by its radius times the slope's sine, and the strip a
ring leaves runs half a stepover each way from there, to the ridges it
shares with the rings beside it. Where the touch is further from the axis
than half a stepover (times the slope's cosine, across), the edge makes all
of that strip on the slope's side, which says, whichever side is still to
finish: so a ring round a hollow, its wall outside it, goes anticlockwise
to climb, and one round a boss clockwise, from the boundary in or from the
middle out alike. Nearer level, under 8° for a 6 mm ball at 0.8 mm, the
strip lies across the axis and the grain in the surface, and the side
still to finish says, as it always did. The slope's sine times the radius
toward the slope's side and half the stepover times its cosine toward the
side still to finish, summed along the ring by length, say which side the
ring makes its surface on, and the ring goes the way that puts that side
where it is asked. The slope is read from where the tool rests either side
of the ring, a quarter of its radius out; the side still to finish from
where the next ring lies (the one cut before it, for the last), since the
rings round a spine are found from the boundary in and cut in either
order.

**The checks read the same side** (from 2026-12-11). CC244 reads a finish
at the surface it makes, as the grain's figures do: the walls at the
tool's side, else the ground where it touches what it leaves, level ground
as both ([decision 0058](0058-does-the-path-make-sense.md), item 5). It read
before where most of what the tool takes lies, the stock still to take
beside the ring included, which says how the chip is cut, not the surface.
On a wall the two agree. On gentle slopes a roughing left terraced, the
terraces stand on the side still to finish and the chip is taken there, so
it noted rings whose surface climbs: on a bowl roughed in 6 mm steps 29 of
its 130, down its wall under 35°. A rule that followed that reading, the
wall deciding only above 35°, was tried: it then noted 9 of the bowl's
rings, but the grain's figures found 447 mm of its 1,484 mm against the
grain cut conventional, all of it on those gentle slopes, where this rule
leaves 1 mm. A finish is for its surface, so the surface decides, and the
check reads it there.

**A ring over a bare top** has no say there: where the tool rests at the
stock's top or above it cuts nothing and makes no surface, so a ring that
runs over a top the stock leaves bare and dips over a rim goes the way the
rim asks. Counted, that length, nearly level, spoke for the side still to
finish and outweighed the rim: every stock here is as high as its part, and
the checks noted such rings on the 3D test part and the bowl.

**A ring that makes its surface on both sides cannot climb all the way
round**: one that runs along a hollow's wall and then round a boss's foot,
as in a pocket with a dome in it, goes the way that puts the more of it,
weighted as above, climbing. The checks note such a ring (CC244) where more
than half of its cutting is the other way.

**Both ways is unchanged**: each ring toward the side still to finish as
before, and each open pass from its nearer end, the fewest links. Asked to
climb, or conventional, an open pass is cut the way asked and the tool goes
back to its start.

**A saved job keeps its meaning**
([decision 0047](0047-a-saved-job-keeps-its-meaning.md)). The job file is
format 5. The step from format 4 writes `direction = "both-ways"` into every
scallop that leaves its direction out, and nothing else, so every job saved
before cuts as it did, and says so when it is saved again. Format 4's
records of defaults and of what an operation resolves to stay as they are;
format 5's are recorded beside them. A test reads each strategy's probe of
format 4's record through the step and holds it to what that record says.
The held fixtures are kept in format 1, so their programs did not move. No
held job, example or test job asks a scallop to climb or cut conventional.
A scallop saved asking either, which no held program has, now cuts as
climbing and conventional mean here.

A program recorded as posted from a setup with a scallop that left its
direction out, or asked to climb, reads as needing to be posted again,
once, with that scallop named as changed: the record is taken of the job
as its format writes it, and format 5 writes the one and leaves out the
other. Posting it again writes the same program for the first, and for a
scallop asked to climb, the program climbing now means. A test holds a
record written by 0.23.0 to this. Avoiding it would mean taking the record,
on both sides, of the job as the format it was posted in writes it: the
format a record was taken in kept with it, and each step that changes a
default given a way back. That was not built.

## What it measures and what it costs

**Against the grain.** Three parts made for the trial of
[decision 0097](0097-cut-by-the-grain.md), with the grain along X: a bowl
(a block 100 by 100 by 25 with a round hollow 80 across and 20 deep), an
oval hollow (100 by 60, 20 deep, in a block 130 by 90 by 25), each roughed
in 6 mm steps leaving 0.5 and finished with a 6 mm ball at 0.8 mm, and the
held dish. The length each scallop finish cuts against the grain, and of
it how much conventional and how much climbing, from the JSON report's
`load.grain`, in millimetres:

| part | scallop as before: against, conventional, climbing | scallop climbing: against, conventional, climbing | with the wall deciding above 35° only |
|---|---|---|---|
| bowl, saying nothing (both ways before) | 1,475; 1,475; 0 | 1,484; 1; 1,482 | 1,484; 447; 1,037 |
| bowl, asked to climb | 1,476; 1,476; 0 | the same as above | the same |
| oval, either | 1,027; 1,027; 0 | 1,057; 0; 1,051 | 1,057; 229; 822 |
| dish, saying nothing | 887; 238; 636 | 887; 2; 873 | 887; 9; 865 |

The rest of each against length is across, going up or down a slope.
Pictures of each, coloured by grain from above, show the against stretches
round the hollows' walls drawn narrow, climbing, where before they were
wide.

**Which side the checks read.** Measured by
`crates/camcraft-session/src/finish_sides.rs`, run by hand, on the held dish
(`fixtures/jobs/dish.camcraft`, its finish made a scallop) and the 3D test
part (`fixtures/jobs/ops-3d.camcraft`, its scallop), each roughed as it is
held: the share of the time the tool cuts climbing or conventional, at the
feeds asked, read as CC244 reads a finish now, at the surface it makes,
and as it read it before, by where most of what the tool takes lies; the
rest is on both sides, or ahead.

| part, region | both ways, at the surface | climb, by the chip | climb, at the surface |
|---|---|---|---|
| dish, hollow | 0.2%, 64.7% | 75.1%, 2.2% | 64.6%, 0.1% |
| dish, boss outside the rim | 99.5%, 0% | 99.6%, 0.1% | 99.5%, 0% |
| dish, all | 60.0%, 25.7% | 89.9%, 0.9% | 85.6%, 0.1% |
| 3D test part, pocket | 3.0%, 78.7% | 51.2%, 6.6% | 73.3%, 7.9% |
| 3D test part, dome in it | 80.5%, 0% | 83.6%, 5.9% | 74.4%, 5.8% |
| 3D test part, outside the pocket | 97.4%, 0% | 97.4%, 0% | 97.4%, 0% |
| 3D test part, all | 69.4%, 22.1% | 82.3%, 2.5% | 88.6%, 2.7% |

From the middle out, the 3D test part's dome reads 18.2% climbing and
42.3% conventional by the chip, 77.6% and 4.5% at the surface.

Read by the chip, CC244 noted 1 of the dish's 39 passes and 2 of the 3D
test part's 50; from the middle out 1 of the dish's 39 and 10 of the 3D
test part's 49, 8 of them down the dome; on a bowl 29 of 130 and on an
oval hollow 24 of 162. Read at the surface, with a ring's length over a
bare top having no say, and a ring noted only where more than half of all
it cuts, its cutting on both sides counted as not against, goes the other
way (decision 0058, item 5), it notes none of the dish's 40 passes, either
way round; 1 of the 3D test part's 54, and from the middle out 3 of 54; 1
of the bowl's 63 and 1 of the oval's 50. Where they are:

- The innermost ring on the bowl's floor, from (−9.5, −0.5, 5.6), where
  the floor rounds up into its wall: 58% of what it cuts conventional, the
  rest on both sides, the floor lying across the tool's axis. Where the
  ground is that near level this rule says the side still to finish, as it
  always did; where it rises, the check reads the slope's side. True as
  read, and of little surface. The three rings inside it and the oval's
  six, noted while only their one-sided cutting counted, cut at most a
  fifth of what they cut conventional, and are not.
- Rings both round the dome's foot and along the pocket's wall, which
  cannot climb all the way round (above): from (−21.5, −10.0, 12.7) either
  way round, 55% and 52%, and from the middle out from (−9.4, −7.7, 11.4),
  52%. True, by a little.
- A ring riding the bare top within a hundredth or two of it all round,
  near the outside: the oval's from (49.3, −29.7, 25.0), at its block's
  corner, 100%, and from the middle out the 3D test part's from (−9.0,
  −16.7, 20.0), 91%. Not looked into: a known limit. Of the rings over a
  bare top that the checks noted before the top had no say, the bowl's
  two, at its block's corner, the oval's other and six of the 3D test
  part's seven are no longer noted.
- No longer noted, as most of what they cut is on both sides: from the
  middle out, the first two rings round the dome's top, from (−8.4, −0.4,
  15.0), whose cap is inside them, on the slope's side, where this rule,
  the ground nearly level, says the side still to finish, outside; and
  from (−17.5, 7.3, 10.0) on the 3D test part.

**What it costs.** Every pass on the dish, the 3D test part and the bowl is
a closed ring, so climbing costs next to nothing there: on the 3D test part
2 lifts either way, one link fewer staying down (38 against 39), 3 mm more
fed and a second less in all; on the bowl about 92 lifts either way. Where
rings are cut open it costs links: the 3D test part's scallop kept to
ground gentler than 30°, its rings cut open where the ground steepens,
lifts 13 times against 5, stays down 31 times against 39, rapids 298 mm
against 140, feeds 2,418 mm against 2,341, and takes 108 s at the feeds
asked against 99 (115 s against 104 on a machine that moves as the
router's).

## What the 3D spiral and contour do

Read at the surface, contour asked to climb climbs: the 3D test part's 22
passes cut on one side 17 s climbing, none conventional, none noted. The 3D
spiral, which has one way round for the whole surface, climbs round a
hollow and cuts conventional round a boss: on the dish the hollow 72.6%
climbing and the boss outside the rim 99.4% conventional, its one pass
noted at 61%; on the 3D test part the pocket 92.2% climbing, the dome 70.5%
and the block's top and outside walls 97.9% conventional, 85.8% of the
whole, its one pass noted at 86%. (By the chip, before: the dish's boss
71.8% conventional, noted at 54%; the 3D test part's dome 71.1% climbing,
noted at 84%.) By the grain along X, the dish's 3D spiral cuts 638 mm of
the 919 mm it cuts against the grain conventional. Left for the owner.
