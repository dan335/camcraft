# 0096 — Scallop climbs unless asked

**Status:** decided, 2026-12-10, by the owner; built. No held program moves:
a job saved before keeps its meaning. A new scallop cuts otherwise.
· **Milestone:** 0.24.0

## Question

Scallop cut both ways where a job left its direction out
([decision 0009](0009-scallop-distance-field.md)): each closed ring
climbing, but each open pass, one a boundary, a slope limit or a face
avoided cuts a ring into, started at whichever end was nearer. In wood that
cuts every other open pass conventional, which can tear the side grain; the
owner saw small chip-out in places on a bowl finished with a ball bit. The
3D spiral and contour already climb unless asked. Should scallop?

## What was decided

**Every pass climbs unless asked**, for every material: one default, as
the 3D spiral's and contour's are, not one that depends on the stock.
*Both ways* is still offered, for less linking where the grain does not
matter, and *conventional* as before.

**A saved job keeps its meaning**
([decision 0047](0047-a-saved-job-keeps-its-meaning.md)). The job file is
format 5. The step from format 4 writes `direction = "both-ways"` into every
scallop that leaves its direction out, and nothing else, so every job saved
before cuts as it did, and says so when it is saved again. Format 4's
records of defaults and of what an operation resolves to stay as they are;
format 5's are recorded beside them. A test reads each strategy's probe of
format 4's record through the step and holds it to what that record says.
The held fixtures are kept in format 1, so their programs did not move.

A program recorded as posted from a setup with a scallop cutting both ways
or climbing reads as needing to be posted again, once: the record is taken
of the job as its format writes it, and format 5 writes the one and leaves
out the other. Posting it again writes the same program.

## What it costs

Nothing, on the two public parts measured
(`crates/camcraft-session/src/finish_sides.rs`, run by hand): the held
dish (`fixtures/jobs/dish.camcraft`, its finish made a scallop at 0.8 mm)
and the 3D test part (`fixtures/jobs/ops-3d.camcraft`, its scallop). Every
pass of either is a closed ring, which both ways already cut climbing, so
climbing cuts the same passes the same way: the same lifts (2 and 2), the
same links staying down (43 and 39), the same feed (4,163 and 8,397 mm)
and the same time (126 and 339 s at the feeds asked). The held measures of
a new scallop on the 3D test part (`regression::ops_3d`), now climbing,
hold as recorded. Where a boundary, a slope limit or a face avoided cuts
rings open, every open pass is now cut as laid, and the tool goes back to
its start rather than taking it from the nearer end.

## What was found

By the checks' own measure of which side the material is on (CC244,
`load/sense.rs`), scallop's climb is not the 3D spiral's on a wall. Scallop
climbs with the side still to finish on the tool's right: inward, from the
boundary in. On a wall round a hollow the material the tool meets is the
wall, outside, so the measure reads its rings there as conventional: all of
the dish's hollow, and 73% of the 3D test part's pocket. Round a boss it
reads them as climbing (99%). Asked to climb, a scallop on the dish now has
10 of its 23 passes noted by CC244 as cutting more than half against the
way asked; on the 3D test part, 11 of 36. The change of default does not
change this: it is what scallop cut both ways too. Left for the owner.

## What the 3D spiral does

It climbs round a hollow and cuts conventional round a boss, as its
setting says: on the dish, all of its time in material in the hollow
climbing and all of it outside the rim conventional, 23% of the whole
conventional; on the 3D test part, the pocket 99% and the dome 96%
climbing, and the block's top and outside walls round the pocket 99.5%
conventional, 83% of the whole, since most of its time is there.
