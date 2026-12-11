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

**Climbing means the material the cutter meets is on the side climbing
puts it**: the tool's right as it goes, with the spindle turning clockwise
(a tool turning the other way, the left). That is what the checks measure
(CC244, `load/sense.rs`): where a ball's end cuts, the side of its axis
where most of what it takes lies. It is judged ring by ring from the
surface under the tool, not from which side is still to finish, nor from
the order the rings are cut in. A ball's end touches the surface up the
slope from its axis, by its radius times the slope's sine, and what it
takes spreads from there round the end toward the side still to finish:
taken as reaching a quarter turn round, as it does in stock as deep as the
radius, its middle lies an eighth of a turn from the touch. Its side of the
axis is then the radius times `sin(slope ± 45°)`, split into the slope's
sine toward the wall and its cosine, times `sin 45°`, toward the side still
to finish. Summed along the ring by length, the sign says which side the
ring meets its material on, and the ring goes the way that puts that side
where it is asked. Where the ground is steeper than 35° the wall decides,
so a ring round a hollow, its wall outside it, goes anticlockwise to climb,
and one round a boss clockwise, whichever way round the rings are cut,
from the boundary in or from the middle out. On gentler ground the side
still to finish decides, as it always did. The slope is read from where
the tool rests either side of the ring, a quarter of its radius out; the
side still to finish from where the next ring lies (the one cut before it,
for the last), since the rings round a spine are found from the boundary
in and cut in either order.

The 35° is where the checks, reading the cut from the material, part on
the held parts and a bowl, not a fact of the surface: how far round the
end the cut reaches depends on the stock the finish is given, a skin where
a roughing finished a wall and terraces a step deep on gentler ground. A
strategy does not see that stock. With half a stepover for the reach, the
first rule tried, the crossover was 8°, and the bowl's wall between 8° and
30° read against: 29 of its 130 rings, where 35° leaves 9.

**A ring that meets material on both sides cannot climb all the way
round**: one that runs along a hollow's wall and then round a boss's foot,
as in a pocket with a dome in it, goes the way that puts the more of it,
weighted as above, climbing. The checks note such a ring (CC244) where more
than half of its one-sided cutting is the other way.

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

## What it costs and what it measures

Measured by `crates/camcraft-session/src/finish_sides.rs`, run by hand, on
two public parts: the held dish (`fixtures/jobs/dish.camcraft`, its finish
made a scallop) and the 3D test part (`fixtures/jobs/ops-3d.camcraft`, its
scallop), each roughed as it is held, and by the report of a bowl made for
the trial (a block 100 by 100 by 25 with a round hollow 80 across and 20
deep, a 6 mm ball at 0.8 stepover, roughed in 6 mm steps leaving 0.5).
Sides are the share of the time the checks read the tool cutting on one
side or the other, at the feeds asked; the rest cuts on both or ahead.

| part, region | scallop both ways: climb, conventional | scallop climb: climb, conventional |
|---|---|---|
| dish, hollow | 18.0%, 59.7% | 75.4%, 1.9% |
| dish, boss outside the rim | 99.6%, 0.1% | 99.6%, 0.1% |
| dish, all | 67.1%, 23.8% | 90.0%, 0.8% |
| 3D test part, pocket | 12.0%, 45.4% | 43.6%, 14.2% |
| 3D test part, dome in it | 89.4%, 0.1% | 89.4%, 0.1% |
| 3D test part, outside the pocket | 97.4%, 0% | 97.4%, 0% |
| 3D test part, all | 70.9%, 13.7% | 80.5%, 4.3% |
| bowl, all | 105 s, 56 s | 139 s, 21 s |

From the middle out the dish's hollow climbs 97.9% and goes conventional
none, the 3D test part's pocket 94.8% and none: the rings turn with the
order, where the side still to finish alone would have turned them round.

CC244 notes none of the dish's 39 passes, 3 of the 3D test part's 50 and 9
of the bowl's 130; from the middle out 1 of the dish's 39 and 2 of the 3D
test part's 49. Where they are, the ring does not know the stock:

- Rings from the boundary in on a top the stock leaves bare (each stock is
  as high as its part), which dip over a hollow's rim where they come
  near it: on the bowl 4, from (−36.8, 37.1, 25.0) in, each 100% against;
  on the 3D test part 3 at its top's height, from (−23.4, 13.7, 20.0) in,
  each 100%, by where they lie the same. The ring's length
  over the top votes for the side still to finish, where nothing is cut;
  what it does cut is over the rim, on the wall's side.
- Three rings down the bowl's wall at about 30°, from (−29.8, −3.9, 12.3)
  down, 53% to 84% against: the roughing's terraces put the cut on the
  wall's side there, a little below 35°.
- Two rings down the bowl's outside at its corner (−50, −50), below its
  top, where the block's sides have no stock either.
- From the middle out, the dish's ring from (−8.2, 18.6, 10.9) and the 3D
  test part's first, from (−21.5, −10.0, 12.7), and one from
  (−9.1, −21.6, 19.5), each 100%: not looked into.

Every pass on the dish, the 3D test part and the bowl is a closed ring, so
climbing costs next to nothing there: on the 3D test part 2 lifts either
way, one link fewer staying down (38 against 39), 2 mm more fed and a
second less in all; on the bowl 91 lifts against 92, 806 s against 805.
Where rings are cut open it costs links: the 3D test part's scallop kept to
ground gentler than 30°, its rings cut open where the ground steepens,
lifts 15 times against 5, stays down 29 times against 39, rapids 362 mm
against 140, feeds 2,437 mm against 2,341, and takes 109 s at the feeds
asked against 99 (118 s against 104 on a machine that moves as the
router's).

## What the 3D spiral and contour do

Read the same way, contour asked to climb climbs: the 3D test part's 24
passes 19 s climbing, none conventional, none noted. The 3D spiral, which
has one way round for the whole surface, climbs round a hollow and cuts
conventional round a boss: on the dish the hollow 99.7% climbing and the
boss outside the rim 71.8% conventional, its one pass noted at 54%; on the
3D test part the pocket 99.2% and the dome 71.1% climbing, the block's top
and outside walls 91.5% conventional, 77.6% of the whole, its one pass
noted at 84%. Left for the owner.
