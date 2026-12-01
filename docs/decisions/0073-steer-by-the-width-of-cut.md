# 0073 — Steer by the width of cut

**Status:** decided, 2026-11-30: the owner asked for it to land. It moves
posted programs. · **Milestone:** 0.14.0

## Question

Adaptive clearing steers each step until the tool's edge in material, where
the step ends, spans the arc the optimal load gives a side cut:
`acos(1 − L/R)` for a load `L` on a tool of radius `R` (decision 0007). An arc
is the load only for a side cut, the material beside the tool and the last
pass's wall behind it. The same arc with the material ahead of the tool, as
where a pass turns into a corner or starts against the material, spans a
chord, and the tool goes into all of it: `2R sin(φ/2)` across, not
`R(1 − cos φ)`. At the held slotted job's load (1.2 mm on a 6 mm tool) the
target's arc straight ahead is 2.68 mm across, more than the limit's 2.4 mm,
twice the load. The scorecard (decision 0069) found the slotted job's
steered passes over the limit at 45 places mid-pass, by a tenth, and the
light outside's 23 pass starts by up to 1.65 times (decision 0072).

What should the steering hold?

## What was decided

**Each step is steered by the width of the cut it takes square to the way it
goes, where it ends** (`Engaged::width`, `camcraft-geom`): of each arc in
material, the part ahead of the tool's middle seen along the way it goes,
`R |sin e − sin s|` of its ends' angles from the heading. A side cut `ae`
deep is `ae` wide whatever arc it gives, a slot the tool's width, and
material straight ahead as wide as its chord: the material a millimetre of
travel takes, over the depth of cut.

No new number. Every arc the steering held is carried over to the width a
side cut that arc deep takes, `R(1 − cos φ)` (`LevelParams::wide`): the
target is the load, the band close enough about it is the target's arc less
and more what was close enough, the limit twice the load (a full slot past a
load of the radius), and less than the air's arc is air. So a plain side
cut, the most of any pass, is steered as it was. What reads the steering's
choice reads the width with it: a step over the target or the limit (the
guards' counts), a step that took the load (a pass going round on the spot
is one that has not), and a step in air.

Left on the arc, as they are about where the material is and not how much:
which side of the tool it is on (a step cutting mostly the wrong way), and
the largest engagement the level reports.

This amends [0007](0007-adaptive-clearing.md), where the target is the
arc `acos(1 − load/R)` and the most a pass may take on the arc of twice the
load: the target is now the load's width and the most twice it, the same
for a side cut. The scorecard (decision 0069) is unchanged: it reads what a
path took, not how it was steered.

## What was tried and not taken

A step's load read as the material it newly cuts over how far it goes, by
area, in place of its width where it ends: measured worse than the width
at the end (the held slotted job 42 bites over the limit where the width
had none, the light pocket 26 where 12, the narrow channel over the limit
where it was within; on a branch, before decision 0072's entry rule).

## Measured

The proof measurement (decisions 0066 and 0069) on every proof part, the held
jobs and a user's full bowl (its job and model outside the repository;
counts and shares only), on `main` (a227969) and with this change, the dev
build. Efficiency is at the feeds asked; the time on the machine is the
owner's machine model's, his router's motion, including its 20 s tool change.
"No guard" is the scorecard's third requirement, no CC247; "round on the
spot" is passes that ended going round on the spot.

| job | bites over the limit | complete | left mm² | no guard | round on the spot | efficiency % | on the machine, s |
|---|---|---|---|---|---|---|---|
| rib-comb | 0 | yes | 0.0 | no | 14 → 18 | 24.1 → 23.0 | 54.2 → 55.9 |
| fin | 0 | yes → no | 0.0 | no | 0 → 9 | 42.9 → 42.0 | 255.3 → 261.6 |
| taper | 0 | yes | 0.0 | yes → no | 0 | 61.4 → 59.9 | 55.3 → 56.5 |
| free-ring | 8 → 2 | no | 0.0 → 0.1 | no | 14 → 19 | 81.6 → 77.6 | 57.5 → 59.0 |
| busy-level | 0 | no | 0.0 | yes → no | 0 → 1 | 33.5 → 33.8 | 766.9 → 747.7 |
| light-pocket | 4 → 1 | no | 0.0 | no | 0 | 26.4 → 26.3 | 635.8 → 637.2 |
| light-outside | 23 → 0 | yes | 0.0 | yes | 0 | 111.0 → 110.8 | 201.0 → 200.8 |
| pocket-10 | 0 | no | 0.0 | no → yes | 0 | 25.0 → 24.5 | 184.5 → 186.7 |
| pocket-40 | 0 | yes | 0.0 | no → yes | 2 → 0 | 18.0 → 17.9 | 77.9 → 77.8 |
| full-pocket | 0 | yes | 0.0 | no | 8 | 10.3 | 61.3 → 61.4 |
| cavity-left | 0 | yes | 0.0 | yes | 0 | - | 20.0 |
| full-sheet | 1071 → 1107 | no | 0.0 | yes | 0 | 44.6 → 44.4 | 142.5 → 142.1 |
| gentle-circle | 4 → 2 | yes | 0.0 | yes | 0 | 47.0 → 46.7 | 302.4 → 302.1 |
| chorded-rounded | 0 | yes | 0.0 | no | 2 → 0 | 25.9 → 25.3 | 197.6 → 201.2 |
| narrow-channel | 0 | yes | 0.0 | no | 0 | 28.6 → 27.5 | 110.9 → 113.6 |
| tiny | 0 | yes | 0.0 | yes | 0 | 50.2 → 50.3 | 27.5 |
| large | 0 | yes | 0.0 | no → yes | 2 → 0 | 38.2 | 1252.5 → 1254.2 |
| slope | 0 | yes | 0.0 | yes | 0 | 71.6 → 71.5 | 323.1 → 323.4 |
| slope-hair | 0 | yes | 0.0 | no | 0 | 68.6 → 68.4 | 333.1 → 333.4 |
| dish | 0 | no → yes | 0.0 | no → yes | 2 → 0 | 54.8 → 55.1 | 165.2 → 164.4 |
| ops-3d | 0 | no | 75.2 | no | 2 → 1 | 46.1 | 212.1 → 211.9 |
| slotted (held) | 48 → 0 | yes | 0.0 | no → yes | 2 → 0 | 65.2 → 61.5 | 254.0 → 268.5 |
| a user's bowl | 0 | no | 0.0 | no | 4 | 49.4 | 1877.2 → 1878.8 |

Every program but the cavity's, which cuts nothing, moves. Of the programs
held by checksum, the roughing of the dish, the grain dish, the 3D
operations and the slotted job move (each job's adaptive operation), and
their hashes are recorded anew on Windows and Linux. The full sheet's
bites are read at its run's cell, coarser than its load asks (decision
0069): its requirement is not known either way.

**What is better.** Bites over the limit: the light outside 23 to none, the
held slotted job 48 to none, the free ring 8 to 2, the gentle circle 4 to 2,
the light pocket 4 to 1 (the one left, at 4.07 times the limit, is a pass
start in the room's corner just after the tool comes down there, as main's
worst, at 7.02 times, was).
No guard changed the path on pocket-10, pocket-40, the large pocket, the dish
and the held slotted job, where one did; the dish now leaves nothing it
could reach.

**What is worse.**

- **The fin newly leaves a crumb**: 0.08 mm wide at its widest, at Z3,
  narrower than the tool and taken by no way along it (CC248), standing its
  level's 3 mm: the skin's most excess goes from 0.04 mm to 3.00 mm, over a
  share of the area measured that rounds to nothing.
- **The free ring leaves 0.1 mm²** (about 1 mm³) it could reach, 0.18 mm
  wide at its widest, where it left none worth a tenth.
- **The taper and the busy level each gain a guard event**: on the taper a
  lifted pass end left against the material with no room to stand off, on
  the busy level a pass ended going round on the spot.
- **Passes ending going round on the spot rise** on the fin (0 to 9), the rib
  comb (14 to 18) and the free ring (14 to 19), with the starts given up
  after it (the fin 0 to 3, the free ring 4 to 7). Traced on the branch the
  change was tried on, whose programs these are byte for byte, 46 of the 50
  times a pass went round on the spot on the fin, the rib comb, the free
  ring and the busy level (starts tried again included), it was beside a piece of material whose widest is thinner than the load,
  where no step, however hard it turns in, takes the load's width, so the
  pass is never fed; the other 4, on the free ring, beside pieces 5.5 to
  7.9 mm wide at their widest, were not traced further.
- **Efficiency falls on most parts**, by 0.1 to 4 points: the light pocket
  26.4 to 26.3, pocket-10 25.0 to 24.5, the held slotted job 65.2 to 61.5,
  the free ring 81.6 to 77.6. Little of it was the bites over the limit:
  what main's bites took past the limit's cross-section, each bite's excess
  by the limit's width by the depth by its eight cells of travel, is
  2.05 mm³ of the light pocket's 3,540 mm³ (0.06 %), 18.2 mm³ of the slotted
  job's 22,325 (0.08 %) and 4.75 mm³ of the free ring's 10,744 (0.04 %), and
  pocket-10 had none. The rest is time: on the slotted job 13 more passes
  (41 to 54), its corners cleared in more, shorter passes, 10.3 s more in air
  at the feed; on pocket-10 a smaller share of the time at the target
  (12.0 % to 9.9 %).
- **A 2D adaptive pocket lifts twice more.** The figures recorded for the
  2D adaptive in `ops_2d`'s pocket with an island go from 5 lifts to 7, and
  from 1,538.0 mm fed to 1,545.1: seen from above, two short passes end
  against the island's wall at the level, each lifting off, where on main a
  link stayed down across the corner between the island and the pocket's
  wall; why they end there was not traced. The figures are recorded anew.
- On the owner's machine model the held slotted job is 14.5 s longer (254.0
  to 268.5 s), the fin 6.3 s, the narrow channel 2.7 s; the busy level is
  19.2 s shorter. A user's bowl is the same within 0.1 %.

**Material thinner than the load is not yet handled.** Steered by the arc, a
step beside a sliver still found the target's arc by turning in, taking
more than the sliver; steered by the width, no step there reaches the load,
and the pass goes round on the spot. How a pass starts and steers where the
load cannot be had is the next work (PROGRESS.md).

## Tests

A module test held that a channel round a boss, slotted round its middle, is
cleared "in a third as many passes" as without the slot. Steered by the
width, it took 127 passes against 381 (on main 110 against 359): three times
fewer exactly, not more. A third was the ratio seen when the test was
written, derived from nothing, and the count holds every pass alike, a long
one round the channel and one under a tenth of a millimetre (the slotted
cut's passes under 0.1 mm long went from 6 to 18). What the test is for is
that the passes go along the channel and not across it: it now holds that
more than half of the passes' length is in passes at least once round (as
long as the slot's way round its middle) with the slot, and less than half
without (with: 67 %, 2,024 of 3,014 mm; without: 9 %, 470 of 4,978 mm; on
main 68 % and 10 %).

A measurement, `the_engagement_along_a_step_against_where_it_ends`, reads
the arc and the width along every pass of four levels exactly against where
each move ends; it is run by hand (`scripts/by-hand.txt`).
