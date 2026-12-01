# 0072 — An entry takes no more than a pass

**Status:** decided, 2026-11-29: the owner set the rule (the target is the
operation's own load and depth, not the preset's reference cut). It moves
posted programs. · **Milestone:** 0.14.0

## Question

The scorecard (decision 0069) found five proof parts over the limit and
attributed most of it, from its summary, to the ways in: helixes and slot
laps. Which of the bites over the limit are the ways in, and how far may a
helix, a slot or a ramp go down a lap?

## What made each bite over the limit

Each bite over the limit (the scorecard's cross-section, over eight cells of
travel, more than the limit's by more than the raster tells) on `32395ef`,
by the moves it holds: a helix (a ramp move that is an arc), a slot lap or a
ramp (a straight ramp move; a slot where the job has slot clearing on), a
steered step within the steering's own lenient reach after an entry (two tool
radii of travel), a pass's start (within the same reach after a pass began
from a link, a stay-down move or the linker's plunge), or a steered pass
further on:

| job | helix | slot lap or ramp | after an entry | pass start | steered, mid-pass | worst, × the limit |
|---|---:|---:|---:|---:|---:|---|
| light-pocket | 11 (1.96) | 0 | 0 | 4 (7.02) | 0 | 7.02, a pass into the room's corner X−11.995 Y−6.995 |
| slotted | 0 | 0 | 0 | 3 (1.03) | 45 (1.12) | 1.12, a steered pass along a side, Z2 |
| free-ring | 0 | 0 | 0 | 0 | 8 (1.13) | 1.13 |
| gentle-circle | 0 | 0 | 0 | 1 (1.05) | 3 (1.13) | 1.13 |
| light-outside | 0 | 0 | 0 | 23 (1.65) | 0 | 1.65, the first pass's first move |

So 11 of the 98 bites are a way in, all the light pocket's helix: the slots
of the held slotted job are not over the limit, its steered passes are, by a
tenth. What the baseline's summary read as the slots taking 2.3 times the
target is its largest cross-section, which is a slot lap's, but under the
limit's (a lap is full width: its cross-section is its width by its depth,
the limit's twice the load by the depth). The slots are over the *target*
on the slotted job, a cut of the tool's width 2 mm deep against a pass of
1.2 mm by 5 mm, 2.0 times the pass's; the light pocket's helix, the tool's
width 0.59 mm a turn against a pass of 0.15 mm by its level's 5 mm, 4.7 times.

## The rule

A cut an entry makes takes no more cross-section than a full pass of its
level does: the load by the level's depth of cut. So a lap of an entry, a
turn of a helix, a lap of a slot's ramp and a lap of any other ramp, goes
down no more than

`load × depth ÷ the width the entry cuts across`,

the level's depth of cut being from the material it stands under (the level
above, cut flat, or the stock's top) to it, and never steeper than the ramp
angle and the most a lap goes down that hold today (the slot's stepdown, the
ramp stepdown).

- **A slot** cuts the tool's diameter across.
- **Any other ramp**, back and forth or round a ring, meets fresh material
  across the tool's width where it goes down, as a slot does: its diameter.
- **A helix** `r` from its axis, as the tool's centre goes, cuts each turn
  the bore's ring between `r − R` and `r + R` (the whole disc where `r` is
  less than the tool's radius), over a turn `2πr` long: across, that ring's
  area over the turn, `((r + R)² − max(0, r − R)²) ÷ 2r`. That is the tool's
  diameter from `r = R` out; more inside it, as the middle of the bore is cut
  by the tool's inner edge every turn: the light pocket's helix, 2.7 mm on a
  3 mm tool, cuts 6.02 mm across.

No new number. With the load a new operation is given (decision 0064: load ×
depth the preset's full-width cut), the most a lap is near the preset's
depth, which is what a lap went down before: a user's bowl 2.14 mm against
2.38. With a light load it is many shallow turns: the light pocket's helix
goes down 0.125 mm a turn where it went 0.59.

## What it amends

- [0052](0052-open-an-area-along-its-middle.md): the depth a lap of a slot,
  the ramp stepdown or a third of the tool, is now also no more than the
  load by the level's depth over the tool's diameter.
- [0063](0063-a-slots-ramp-fed-by-its-slope.md): unchanged in rule (a slot is
  fed by its slope, steep through the air); its "the slot's stepdown is now
  all that stands between the slot and a heavier cut" is no longer so: the
  pass's cross-section does too.
- [0064](0064-how-deep-and-how-wide-adaptive-cuts.md) §3: the preset's depth
  is still the most a lap goes down, and the pass's cross-section is now
  also.
- [0066](0066-adaptive-clearing-without-hacks.md) stage 5: which helix (the
  largest that fits) and where a slot's ramp starts are unchanged; how fast
  each goes down is this record's.

Decision 0066's middle-line mend (`486d519` on `adaptive-rework`, the line
stepping no more than half the region deep) is not carried: it moves no held
program by itself, and helps an entry only where a ramp is made along the
true middle line, which nothing here does (the ramp where no helix fits keeps
its half-depth ring).

## Measured

The proof measurement (decision 0066) on every proof part, the held jobs and
a user's full bowl (its job and model outside the repository; ratios only),
before and after, the dev build. The limit, completeness, the skin and the
guards: no part moves on any of them but the light pocket, whose bites over
the limit go from 15 to 4, its eleven at the helix gone (its four at pass
starts, one into the room's corner at 7 times the limit, stay). Nothing else
over the limit moves, as none of it was an entry.

What moves is time, on the jobs whose entries went down faster than a pass
takes (efficiency at the feeds asked; the owner's machine model's time, his
router's motion, including its 20 s tool change):

| job | efficiency % | time fed, min | on the machine, s |
|---|---|---|---|
| light-pocket | 38.9 → 26.4 | 6.71 → 9.89 | 444.7 → 635.8 |
| pocket-10 | 31.8 → 25.0 | 2.06 → 2.62 | 151.1 → 184.5 |
| pocket-40 | 19.1 → 18.0 | 0.85 → 0.91 | 74.7 → 77.9 |
| chorded-rounded | 27.3 → 25.9 | 2.71 → 2.85 | 189.0 → 197.6 |
| slotted (held) | 83.7 → 65.2 | 2.91 → 3.75 | 203.4 → 254.0 |
| a user's bowl | 49.5 → 49.4 | 30.18 → 30.20 | 1875.8 → 1877.2 |

Each fell because its entries took more than a pass and now take a pass's:
the pockets' helixes at light loads went down 0.59 mm a turn, the tool's
width and more across, where a pass at a tenth of the tool takes 0.6 mm by
its level's depth; the held
slotted job's slots 2 mm a lap, twice its passes' cross-section, now 1 mm.
The bowl's slots were within a tenth of it. The rest of the proof parts
and held jobs post the same programs. Generation is the same (an entry's
descent is worked out as the path is written); each run's time beside it
follows the longer programs' simulation.

## One ramp where the slot is all there is: not built

Where what a slab's slot leaves is narrower than the load on both sides, the
slot could go on down through the slabs below without stopping to finish
each level, saving the wedge each slab's own first lap takes from nothing.
It is not a contained change:

- Slabs are worked side by side, each from the stock as it stands at its
  levels (`worked_slabs`); a lower slab knows nothing of an upper slab's
  slot, and would go down its own. It would need to be told the slot is
  already cut down to it, and its entry to be the continuation's end.
- The order the path is written in is slab by slab, each level's passes then
  the next (`cut_order`). One ramp through the slabs means writing that
  slot's laps for several slabs, then each slab's passes along its sides: an
  order across slabs, by area, that the cut order does not have.
- Which areas qualify needs each lower slab's area to be the same middle line
  as the slot above (a channel of the same width all the way down), which
  is known only once the lower slab's level is found.

So it waits for the slabs' order to be rebuilt, as decision 0066 already
found for starting a slab's first slot nearest the tool.
