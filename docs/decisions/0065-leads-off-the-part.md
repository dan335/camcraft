# 0065 — Leads off the part, along its normal

**Status:** proposed, 2026-11-28, for the owner to decide · **Milestone:** 0.14.0

## Question

A user's bowl, finished by the 3D spiral with a 9.525 mm ball, ends at the
foot of its outside wall. The posted program's last moves are the last cut,
travelling along the wall, a quarter arc in the upright plane of travel, and
straight up: X does not change, and the ball rises the wall's whole height
with its side at no room to the finished surface at the part's widest point.
A simulation written apart from camcraft measures 0.18 mm of room beside the
rapid that follows, on 0.2 mm cells: nothing. It is no gouge and no check
fails, but it rubs a finished surface and is likely to mark it. Why does a
finish leave a wall so, and how should it?

## What was found

- **The lead is upright by construction.** A finish's vertical lead
  ([decision 0004](0004-linking-and-entries.md)) is an arc of the lead radius
  (a tenth of the tool) in the upright plane through the pass's direction,
  from that direction to straight up (`entry::lead_out`, its mirror
  `lead_in`, the radius from `vertical_leads` in `run/operation/link.rs`).
  Off a floor that is away from the part. Off a wall the plane holds the
  wall's own tangent, so the arc and the retract after it run along the wall:
  the tool leaves no room beside it, whatever the radius.
- **Every strategy with that lead does it.** The finishes over the part
  (Parallel, Scallop, the 3D spiral, Spiral, Radial, Morphed Spiral, Pencil,
  Project, Morph), and Contour and Ramp, whose rings run beside walls at a
  level, take it (`Uses::lead_radius`). A trace has the same arcs but follows
  its curve at the curve's own height, as a 2D operation does; a profile's,
  a bore's and a circular's vertical arcs are part of their own leads
  ([decision 0006](0006-2d-linking-and-arcs.md)). None of these is changed.
- **The spiral's start is another fault.** On the same job the spiral goes
  1.85 mm straight down into material at the plunge feed at its start. That
  is what the roughing left over the spiral's first point, entered as
  decision 0034 says a finish is, straight down where the lead's top is in
  material; no lead, upright or not, goes there, and the rule below does not
  touch it. It is left as it is, to be looked at with the roughing.

## Decision

**A lead turns from the pass to the normal of the part, away from it**
(`path/linker/lead.rs`, `LinkParams::leads_off_the_part`). Out of a pass: an
arc of the lead radius in the plane of the pass's direction and the normal,
from the one to the other, its centre the radius off the pass square to it,
towards the normal; then up, as before. Into a pass, the same arc run the
other way, the tool coming down onto its far end as onto the vertical lead's
top. Off a floor the normal is straight up and the lead is the vertical one,
built as it always was; off a wall it is sideways, level; on a slope between
the two. Where the lead off the part is the vertical one to the tolerance, the
vertical one is taken, so a floor's leads do not move.

**The normal comes from the pass and the part a lead radius either side of
it** (`Linker::normal_at`). The linker has the pass's own direction where it
ends or starts, and the drop of the operation's tool onto the part, the
surface its tip rides. The normal is square to the pass, as the pass runs
along that surface. Across it, the drop a lead radius to each side, square to
the pass seen from above, says a plane through the pass on that side: through
the line from where the tool is to where its tip rests there, or straight down
where nothing is under the tool. On a smooth surface the two are its tangent
plane. Beside a wall the tool's side is against but does not rest on, the drop
leaps up on the wall's side, and on the other side it is the floor or nothing:
each plane lies against what is on its side, and the sum of their normals
points away from both. The step is the lead's own radius, the scale of the
move asked about, and nothing else is chosen.

The contact a drop gives ([decision 0049](0049-where-and-how-the-tool-touches.md))
was the other source looked at: it is exact where the tool rests on the part,
but a wall the tool's side is against, which the drop does not see at the
tool's own place, is exactly what this is about, and the contact there is the
floor's or nothing (decision 0049 found the same of Contour's rings). A normal
from four quarters, ahead and behind with each side, was tried and taken out:
with nothing under the tool ahead and behind, as at the bowl's foot below its
bottom, the falls cancelled the wall and the sum came to nothing.

**Each lead off the part is held to three things, and is otherwise the
vertical lead**, with the tests it had (decisions 0004, 0034):

- it keeps clear of the part, the tool a tolerance slimmer at every chord of
  it, as the vertical lead is asked;
- it keeps out of the part as the check of the program asks it of every move
  (`Surface::keeps_out`);
- its far end, where the tool goes up from or comes down to, is out of the
  material as it stands: no more than the tolerance into the tool's own
  shape there (`Linker::in_material`). That is what the vertical lead into a
  finishing pass is asked of its top, measured against the tool's shape
  rather than its flat disc, since a disc beside a wall always holds the
  wall. A test of every chord against the material was tried first: beside a
  wall a ball's side meets the material nearly upright, so a chord a
  thousandth of a millimetre nearer the wall than the pass read tenths of a
  millimetre deep, and 82 of the 200 leads out on `passes` were refused for
  slivers.

Where any fails the lead has no room, and the vertical lead is taken where it
fits, or none, as before. The run's line for the operation says how many
leads went off the part and how many went upright for want of room.

## Measured

Every held job (`examples/*.camcraft`, `fixtures/jobs/*.camcraft`) and a
user's bowl were posted by the build before this change and by this one.
The programs that move are the finishes over the part and the contours;
every 2D operation's, every roughing's, the sheet's and the slotted job's
are the same, byte for byte. Every setup passes every check it passed, with
no gouges (the simulator's verify, 0 on every job before and after), and
every check's and note's line is the same but one: on the rail jig, CC206
counts 12,954 columns left more than 1 mm above the part where it counted
12,952, of the same tallest, where the cutter could not reach.

CC206 has read leftover across beside a steep wall since 2026-12-03
([decision 0045](0045-a-gouge-check-on-the-part-itself.md#leftover-read-across-too-2026-12-03));
its counts here are as measured then, by the rule before.

For each program that moves: the time at the feeds asked, the rapid travel,
the lifts (rapids straight up), and the room beside each retract after a cut
(each move straight up after a feed move, at the retract feed into a rapid,
or a rapid): the least distance from the tool, its shank running on up, to the part,
sideways, at the retract's start, which is the least along it since the tool
only rises, measured from the posted program read back as a controller reads
it, by growing the tool sideways until its drop meets the part.

Each figure is before / after.

| Job | Program | At the feeds, min | Rapids, mm | Lifts | Retracts | Least room, mm | Under 0.05 mm |
|---|---|---|---|---|---|---|---|
| rail-jig | top-02-finish | 25.107 / 24.710 | 9435 / 9494 | 75 / 74 | 75 / 74 | 0.000 / 0.000 | 36 / 20 |
| ops-3d | top-02-scallop | 5.668 / 5.640 | 56 / 68 | 1 / 1 | 2 / 2 | 3.000 / 3.000 | 0 / 0 |
| ops-3d | top-03-parallel | 6.448 / 6.435 | 89 / 67 | 3 / 2 | 3 / 2 | 0.054 / 0.652 | 0 / 0 |
| ops-3d | top-04-contour | 4.236 / 4.218 | 404 / 431 | 12 / 12 | 12 / 12 | 0.000 / 0.001 | 5 / 1 |
| passes | pocket-02-parallel-pulled | 0.136 / 0.136 | 18 / 18 | 1 / 1 | 1 / 1 | 1.357 / 1.431 | 0 / 0 |
| passes | pocket-03-scallop-trimmed | 0.220 / 0.218 | 22 / 22 | 2 / 2 | 2 / 2 | 0.594 / 0.594 | 0 / 0 |
| passes | pocket-04-scallop-band | 1.576 / 1.540 | 181 / 199 | 5 / 5 | 5 / 5 | 0.000 / 0.594 | 1 / 0 |
| passes | pocket-05-parallel-band | 1.611 / 1.601 | 154 / 162 | 3 / 3 | 3 / 3 | 0.059 / 0.650 | 0 / 0 |
| passes | pocket-06-parallel-avoid | 6.316 / 6.306 | 193 / 208 | 5 / 9 | 6 / 9 | 0.000 / 0.348 | 1 / 0 |
| passes | pocket-07-spiral | 7.030 / 6.970 | 668 / 679 | 16 / 15 | 16 / 15 | 0.054 / 0.652 | 0 / 0 |
| passes | pocket-08-radial | 10.039 / 10.029 | 128 / 104 | 4 / 3 | 4 / 3 | 0.054 / 0.652 | 0 / 0 |
| passes | pocket-09-morphed-spiral | 12.514 / 12.285 | 167 / 146 | 5 / 4 | 5 / 4 | 0.054 / 0.588 | 0 / 0 |
| passes | pocket-11-contour-climb | 4.339 / 4.322 | 405 / 430 | 12 / 12 | 12 / 12 | 0.000 / 0.001 | 5 / 1 |
| passes | pocket-12-contour-both | 4.341 / 4.322 | 403 / 430 | 12 / 12 | 12 / 12 | 0.000 / 0.001 | 5 / 1 |
| dish | top-02-spiral | 2.392 / 2.391 | 27 / 28 | 1 / 1 | 1 / 1 | 0.013 / 0.411 | 1 / 0 |
| a user's bowl | Setup-1-02-3d-spiral | 28.465 / 28.464 | 108 / 110 | 1 / 1 | 1 / 1 | 0.019 / 0.971 | 1 / 0 |

The least room of 3 mm on `ops-3d`'s scallop is as far as it was measured.
The rail jig's and the contours' least, under a hundredth of a millimetre, is a
ring ending in a pocket's corner, below.

On a user's bowl the spiral's last lead now leaves its wall sideways, and
the ball rises with 0.97 mm beside it where it had 0.02; the simulation
written apart measures 0.93 mm of room beside the last rapid on its 0.2 mm
cells, where it measured 0.18, and the same material left, the same depth of
cut and the same 1.85 mm straight down at the start.

How often a lead off the part had no room, in and out, on each job:

| Job | Operation | Off the part | Upright for want of room |
|---|---|---:|---:|
| rail-jig | finish | 87 | 93 |
| ops-3d | scallop | 5 | 1 |
| ops-3d | parallel | 38 | 0 |
| ops-3d | contour | 21 | 3 |
| passes | parallel-pulled | 1 | 1 |
| passes | scallop-trimmed | 1 | 2 |
| passes | scallop-band | 8 | 1 |
| passes | parallel-band | 12 | 0 |
| passes | parallel-avoid | 55 | 2 |
| passes | spiral | 81 | 1 |
| passes | radial | 40 | 0 |
| passes | morphed-spiral | 137 | 11 |
| passes | contour-climb | 21 | 3 |
| passes | contour-both | 21 | 3 |
| dish | spiral | 1 | 0 |
| a user's bowl | 3d-spiral | 1 | 0 |

Of 651 leads off the part asked for, 530 were taken and 121 had no room, 19%.
Of the rail jig's leads, 84 reached the part on a run that said why, made
with the test of every chord against the material tried first (its links
otherwise the same but one); the rest of its 93 end in what the roughing left. Most are
rings round a wall that end in a corner of a pocket: the arc, turning from the
ring, runs into the next wall, as the vertical one does, and the tool rises
along the wall with no lead at all, as before.

Every program's time at the feeds is less, and where its rapids are longer,
the most 59 mm on the rail jig's finish, they take less time at 5000 mm/min
than the feeds save, on every program.

## Worse, and left

- **Lifts, as first built, and put right.** Parallel with the dome avoided
  lifted 9 times where it lifted 5, and three of `ops-3d`'s single-finish
  variants (`regression::ops_3d`) once more each, near the dome: a lead now
  ends lower than its cut, or the next lead's top stands higher than the
  last lead's end, and the link across and down went only to a way in that
  started lower. The link was changed for it (below), and no program lifts
  more than it did before the leads changed.
- **Pencil at forty degrees** (`regression::ops_3d`) feeds 1.4 mm more
  (0.65%), its leads' arcs; it leaves the same within 0.2%.
- **The rail jig's CC206** counts two more columns left above the part (of
  12,952), where the vertical lead out took a little the sideways one does
  not.
- **A ring ending in a pocket's corner** has no lead off the part nor
  vertical one (above).
- **A pass ending straight up or down** has no way across it seen from above,
  and keeps no lead, as before.

## Considered and not chosen

- **Only the lead out.** The lead in is its mirror, and coming down onto a
  pass beside a wall along the wall rubs it the same way; it takes the same
  rule.
- **A test of the whole lead against the material** (above).
- **Turning on to straight up after the normal**, so the arc ends tangent to
  the retract: the normal is the way that leaves the surface, and a turn on
  from it to straight up brings the tool's side back along a wall.

## Amended 2026-11-29: across and down, at the higher end

**What it was.** Where a finish's link does not stay down over the part, it
went off the cut along its lead, across at the height the tool came off, and
down onto the next pass's way in, only where that way in started lower than
the tool came off (`Linker::across_and_down`, decision 0004 amended
2026-11-21, decision 0034 amended): it was made for a ring under a ring down
a steep wall. With the vertical lead the tool always came off higher than
its cut. A lead off the part along its normal can end lower than its cut,
where the pass ends going downhill, and a lead onto the next pass along its
normal can start higher than the last lead's end, on a slope; either way the
link lifted, a hop of about 2.5 mm, where it went across and down before.

**What it is.** Over the part, across at the highest of where the cut ended,
where the tool came off it, and where the way in goes down to before its
lead: straight up off the last first where that is higher, at the retract
feed as a lift goes, then across, then down the way in. So no end of the link
is gone below and which end is the higher does not decide it. It is held to
the same checks as before, every one at the height across: the part reaching
above it along the way, the material cut more than a cut step, faces avoided
rubbed, a steep fall, the rest of the tool and the check of the part on
every piece.

**What the one-sidedness protected, and still does.**

- **A way across arriving on the pass itself.** Before, going across and
  down always came down onto what it arrived over. Taken at the higher end,
  a way in that is a plunge onto a pass at the height across would be a
  level move onto the part, which is the ways over the part's to make, and
  they keep off faces avoided where this does not ask. So it still never
  arrives across onto the pass: only above it, or onto a lead's top, which
  is off the part (`a_link_over_faces_avoided_lifts` holds it).
- **A level strategy going up.** A strategy cut level by level (a pocket, a
  profile, a contour's own levels) goes across and down only to a lower
  level, at the height it came off, and lifts clear to a higher one
  (`a_level_link_stays_down_only_clear_of_the_part`). Its leads are upright,
  so it never comes off lower than its cut; nothing here asks it to change,
  and it does not.

**Measured.** The same jobs, posted before the leads changed, with the
leads, and with the link as well, and every variant of `regression::ops_3d`
the leads or the link moved, its job written out and posted the same way.
Each figure is before / with the leads / with the link. *Lifted links* are
the links that lift, counted as the rapids that go across; *rapids straight
up* are what the program's lifts were counted as above.

| Job | Program | Lifted links | Rapids straight up | At the feeds, min | Rapids, mm | Least room, mm |
|---|---|---|---|---|---|---|
| a user's bowl | Setup-1-02-3d-spiral | 0 / 0 / 0 | 1 / 1 / 1 | 28.465 / 28.464 / 28.464 | 108 / 110 / 110 | 0.019 / 0.971 / 0.971 |
| dish | top-02-spiral | 0 / 0 / 0 | 1 / 1 / 1 | 2.392 / 2.391 / 2.391 | 27 / 28 / 28 | 0.013 / 0.411 / 0.411 |
| ops-3d | top-02-scallop | 1 / 1 / 1 | 1 / 1 / 1 | 5.668 / 5.640 / 5.640 | 56 / 68 / 68 | 3.000 / 3.000 / 3.000 |
| ops-3d | top-03-parallel | 2 / 1 / 1 | 3 / 2 / 2 | 6.448 / 6.435 / 6.435 | 89 / 67 / 67 | 0.054 / 0.652 / 0.652 |
| ops-3d | top-04-contour | 11 / 11 / 11 | 12 / 12 / 12 | 4.236 / 4.218 / 4.218 | 404 / 431 / 431 | 0.000 / 0.001 / 0.001 |
| passes | pocket-02-parallel-pulled | 0 / 0 / 0 | 1 / 1 / 1 | 0.136 / 0.136 / 0.136 | 18 / 18 / 18 | 1.357 / 1.431 / 1.431 |
| passes | pocket-03-scallop-trimmed | 1 / 1 / 1 | 2 / 2 / 2 | 0.220 / 0.218 / 0.218 | 22 / 22 / 22 | 0.594 / 0.594 / 0.594 |
| passes | pocket-04-scallop-band | 4 / 4 / 4 | 5 / 5 / 5 | 1.576 / 1.540 / 1.540 | 181 / 199 / 199 | 0.000 / 0.594 / 0.594 |
| passes | pocket-05-parallel-band | 2 / 2 / 2 | 3 / 3 / 3 | 1.611 / 1.601 / 1.601 | 154 / 162 / 162 | 0.059 / 0.650 / 0.650 |
| passes | pocket-06-parallel-avoid | 5 / 8 / 4 | 5 / 9 / 5 | 6.316 / 6.306 / 6.283 | 193 / 208 / 181 | 0.000 / 0.348 / 0.348 |
| passes | pocket-07-spiral | 15 / 14 / 14 | 16 / 15 / 15 | 7.030 / 6.970 / 6.979 | 668 / 679 / 679 | 0.054 / 0.652 / 0.652 |
| passes | pocket-08-radial | 3 / 2 / 2 | 4 / 3 / 3 | 10.039 / 10.029 / 10.029 | 128 / 104 / 104 | 0.054 / 0.652 / 0.652 |
| passes | pocket-09-morphed-spiral | 4 / 3 / 2 | 5 / 4 / 3 | 12.514 / 12.285 / 12.352 | 167 / 146 / 115 | 0.054 / 0.588 / 0.588 |
| passes | pocket-11-contour-climb | 11 / 11 / 11 | 12 / 12 / 12 | 4.339 / 4.322 / 4.322 | 405 / 430 / 430 | 0.000 / 0.001 / 0.001 |
| passes | pocket-12-contour-both | 11 / 11 / 11 | 12 / 12 / 12 | 4.341 / 4.322 / 4.322 | 403 / 430 / 430 | 0.000 / 0.001 / 0.001 |
| rail-jig | top-02-finish | 72 / 71 / 66 | 75 / 74 / 69 | 25.107 / 24.710 / 24.691 | 9435 / 9494 / 9344 | 0.000 / 0.000 / 0.000 |
| ops_3d-a_contour_avoiding_the_dome | top-02-finish | 12 / 12 / 12 | 13 / 13 / 13 | 4.087 / 4.046 / 4.046 | 602 / 641 / 641 | 0.000 / 0.000 / 0.000 |
| ops_3d-a_morph_between_open_curves | top-02-finish | 0 / 0 / 0 | 1 / 1 / 1 | 0.680 / 0.680 / 0.680 | 28 / 28 / 28 | 0.679 / 0.906 / 0.906 |
| ops_3d-a_morph_one_way | top-02-finish | 0 / 0 / 0 | 1 / 1 / 1 | 1.549 / 1.548 / 1.548 | 38 / 38 / 38 | 0.916 / 1.009 / 1.009 |
| ops_3d-a_new_3d_spiral | top-02-finish | 0 / 0 / 0 | 1 / 1 / 1 | 11.038 / 11.038 / 11.038 | 32 / 33 / 33 | 0.611 / 0.845 / 0.845 |
| ops_3d-a_new_contour | top-02-finish | 14 / 14 / 14 | 15 / 15 / 15 | 4.267 / 4.224 / 4.224 | 621 / 663 / 663 | 0.000 / 0.000 / 0.000 |
| ops_3d-a_new_morph | top-02-finish | 0 / 0 / 0 | 1 / 1 / 1 | 1.550 / 1.550 / 1.550 | 38 / 38 / 38 | 0.916 / 1.009 / 1.009 |
| ops_3d-a_new_parallel | top-02-finish | 0 / 0 / 0 | 1 / 1 / 1 | 7.325 / 7.325 / 7.325 | 26 / 26 / 26 | 3.000 / 3.000 / 3.000 |
| ops_3d-a_new_pencil | top-02-finish | 0 / 0 / 0 | 1 / 1 / 1 | 0.165 / 0.165 / 0.165 | 25 / 25 / 25 | 3.000 / 3.000 / 3.000 |
| ops_3d-a_new_project | top-02-finish | 2 / 2 / 2 | 3 / 3 / 3 | 0.164 / 0.163 / 0.163 | 119 / 120 / 120 | 0.679 / 0.779 / 0.779 |
| ops_3d-a_new_ramp | top-02-finish | 2 / 2 / 2 | 3 / 3 / 3 | 4.079 / 4.077 / 4.077 | 110 / 114 / 114 | 0.000 / 0.600 / 0.600 |
| ops_3d-a_new_scallop | top-02-finish | 0 / 0 / 0 | 1 / 1 / 1 | 6.553 / 6.553 / 6.553 | 33 / 34 / 34 | 0.161 / 0.815 / 0.815 |
| ops_3d-a_new_spiral | top-02-finish | 1 / 1 / 1 | 2 / 2 / 2 | 7.155 / 7.155 / 7.155 | 86 / 86 / 86 | 0.000 / 0.000 / 0.000 |
| ops_3d-a_parallel_avoiding_the_dome | top-02-finish | 9 / 10 / 7 | 10 / 11 / 8 | 6.764 / 6.765 / 6.769 | 137 / 146 / 103 | 0.012 / 0.012 / 0.012 |
| ops_3d-a_parallel_avoiding_the_dome_without_clearance | top-02-finish | 8 / 6 / 4 | 9 / 7 / 5 | 6.817 / 6.786 / 6.769 | 70 / 66 / 50 | 0.000 / 0.000 / 0.000 |
| ops_3d-a_parallel_avoiding_the_top | top-02-finish | 2 / 2 / 2 | 3 / 3 / 3 | 3.874 / 3.872 / 3.872 | 101 / 103 / 103 | 0.122 / 0.479 / 0.479 |
| ops_3d-a_parallel_leaving_stock_on_the_floor | top-02-finish | 0 / 0 / 0 | 1 / 1 / 1 | 7.212 / 7.212 / 7.212 | 26 / 26 / 26 | 3.000 / 3.000 / 3.000 |
| ops_3d-a_parallel_machining_the_floor_alone | top-02-finish | 8 / 5 / 5 | 9 / 6 / 6 | 0.749 / 0.716 / 0.716 | 89 / 74 / 74 | 0.013 / 0.013 / 0.013 |
| ops_3d-a_pencil_at_forty_degrees | top-02-finish | 0 / 0 / 0 | 1 / 1 / 1 | 0.159 / 0.160 / 0.160 | 26 / 25 / 25 | 3.000 / 3.000 / 3.000 |
| ops_3d-a_pencil_with_a_ball_that_fits_the_fillets | top-02-finish | 1 / 1 / 1 | 1 / 1 / 1 | 0.103 / 0.103 / 0.103 | 64 / 64 / 64 | 3.000 / 3.000 / 3.000 |
| ops_3d-a_pencil_with_two_stepovers | top-02-finish | 1 / 2 / 1 | 2 / 3 / 2 | 0.529 / 0.536 / 0.526 | 57 / 60 / 58 | 0.058 / 0.413 / 0.504 |
| ops_3d-a_project_a_millimetre_up | top-02-finish | 2 / 2 / 2 | 3 / 3 / 3 | 0.157 / 0.157 / 0.157 | 117 / 117 / 117 | 1.196 / 1.227 / 1.227 |
| ops_3d-a_project_the_other_way | top-02-finish | 2 / 2 / 2 | 3 / 3 / 3 | 0.164 / 0.163 / 0.163 | 119 / 120 / 120 | 0.679 / 0.779 / 0.779 |
| ops_3d-a_project_with_the_larger_ball | top-02-finish | 2 / 2 / 2 | 3 / 3 / 3 | 0.162 / 0.161 / 0.161 | 126 / 126 / 126 | 0.506 / 1.267 / 1.267 |
| ops_3d-a_ramp_at_half_a_degree | top-02-finish | 2 / 2 / 2 | 3 / 3 / 3 | 4.390 / 4.388 / 4.388 | 114 / 118 / 118 | 0.000 / 0.600 / 0.600 |
| ops_3d-a_ramp_avoiding_the_dome | top-02-finish | 3 / 3 / 3 | 4 / 4 / 4 | 3.958 / 3.957 / 3.957 | 141 / 144 / 144 | 0.000 / 0.000 / 0.000 |
| ops_3d-a_ramp_two_millimetres_a_lap | top-02-finish | 2 / 2 / 2 | 3 / 3 / 3 | 2.259 / 2.258 / 2.258 | 116 / 120 / 120 | 0.000 / 0.451 / 0.451 |
| ops_3d-a_scallop_avoiding_the_dome | top-02-finish | 2 / 2 / 2 | 2 / 3 / 3 | 5.867 / 5.865 / 5.865 | 76 / 80 / 80 | 0.000 / 0.592 / 0.592 |
| ops_3d-a_scallop_machining_the_floor_alone | top-02-finish | 2 / 2 / 2 | 3 / 3 / 3 | 0.618 / 0.611 / 0.611 | 93 / 96 / 96 | 0.422 / 0.577 / 0.577 |
| ops_3d-a_spiral_avoiding_the_dome | top-02-finish | 8 / 7 / 5 | 9 / 8 / 6 | 6.621 / 6.580 / 6.564 | 72 / 80 / 64 | 0.010 / 0.010 / 0.010 |

The link moves four held programs the leads had moved (the rail jig's finish,
and `passes`'s parallel-avoid, spiral and morphed spiral), and nothing else:
every 2D operation's, roughing's, the sheet's and the slotted job's programs
are as they were before either change, byte for byte. Every check's and
note's line is as it was before the leads changed but the rail jig's CC206,
above; no job and no variant gouges.

No program lifts for more links than before the leads changed. One count
of rapids straight up is higher, and it is no lift more: Scallop with the
dome avoided lifts for the same two links as before, but one of them, its
lead now ending lower over less material, feeds up only to the safe distance
above it and rapids the rest of the way, where it fed all the way up.

What is worse than before the leads changed, besides the leads' own figures
above: Parallel with the dome avoided feeds 6.769 minutes where it fed 6.764
(0.3 s more), as two links that lifted now go across at the feed, and its
rapids are 34 mm shorter, so at 5000 mm/min it takes less time all told.
