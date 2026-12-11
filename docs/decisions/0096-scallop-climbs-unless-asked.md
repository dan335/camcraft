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
(CC244, `load/sense.rs`), and it is judged ring by ring from the surface
under the tool, not from which side is still to finish. Along a ring the
cutter meets material on two sides: up the slope, where it touches the
surface, the more the steeper (its radius times the slope's sine); and on
the side still to finish, the skin the next ring takes, about half a
stepover of it beyond where the tool touches (half the stepover times the
slope's cosine). Summed along the ring, by length, the greater says which
side the ring meets its material on, and the ring goes the way that puts
that side where it is asked. On a wall the wall decides, so a ring round a
hollow, its wall outside it, goes anticlockwise to climb, and one round a
boss clockwise, whichever way round the rings are cut, from the boundary in
or from the middle out. On level ground the side still to finish decides,
as it always did, so level ground cuts as before. The slope is read from
where the tool rests either side of the ring, a quarter of its radius out.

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
scallop), each roughed as it is held. Sides are the share of the time the
tool's side is in material, at the feeds asked.

| part, region | scallop both ways: climb, conventional | scallop climb: climb, conventional |
|---|---|---|
| dish, hollow | 0%, 100% | 100%, 0% |
| dish, outside the rim | 99.5%, 0% | 99.5%, 0% |
| dish, all | 88.9%, 10.7% | 99.6%, 0% |
| 3D test part, pocket | 13.4%, 72.9% | 71.0%, 17.0% |
| 3D test part, dome in it | 80.9%, 0% | 66.1%, 14.6% |
| 3D test part, outside the pocket | 98.7%, 0% | 98.7%, 0% |
| 3D test part, all | 80.3%, 15.0% | 91.4%, 4.2% |

CC244 notes none of the dish's 23 passes climbing (10 before), and 2 of the
3D test part's 36 (11 before): rings in the pocket between its wall and the
dome's foot, which meet material on both sides. From the middle out the
dish climbs as from the boundary in: 99.1% of its side's time climbing,
none of its passes noted, where its side still to finish would have turned
every ring round.

**Where the rule and the checks part.** CC244 reads the side on which
material stands above the ball's middle, which is the stock left: on a
steep wall the wall's skin, but on gentler ground the stock beyond the
tool, on the side still to finish, and most of all a roughing's terraces.
The rule reads the side the tool touches the surface on, where the finished
surface is cut. The two agree on walls, on the dish both ways round, and
from the boundary in round a boss, where the side still to finish is the
wall's. They part from the middle out round a boss that a roughing left
terraced: on the 3D test part, whose roughing steps down 6 mm, 5 rings
down the dome's side from the middle out are noted as wholly against, and
the dome reads 37% climbing and 49% conventional. The rule was kept: a
strategy does not know the stock it is given, and where the finished
surface is cut is what tears or not.

Every pass on either part is a closed ring, so climbing costs next to
nothing there: the same lifts (2 and 2), and on the 3D test part one link
fewer staying down (38 against 39), 3 mm more fed and a second less in all.
Where rings are cut open it costs links: the 3D test part's scallop kept to
ground gentler than 30°, its rings cut open where the ground steepens,
lifts 13 times against 5, stays down 31 times against 39, rapids 298 mm
against 140, feeds 2,418 mm against 2,341, and takes 108 s at the feeds
asked against 99 (115 s against 104 on a machine that moves as the
router's).

## What the 3D spiral does

It climbs round a hollow and cuts conventional round a boss: on the dish,
all of its time with its side in material in the hollow climbing and all
of it outside the rim conventional, 23% of the whole conventional; on the 3D
test part, the pocket 99% and the dome 96% climbing, and the block's top and
outside walls round the pocket 99.5% conventional, 83% of the whole, since
most of its time is there. Left for the owner.
