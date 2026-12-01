# 0070 — Feed from the cut

**Status:** proposed, 2026-11-29: stage 1 of adaptive clearing designed from
what it is for (decision 0069), for the owner to accept, change or reject.
It is a job key, off by default; with it off no program changes, and the
held programs' hashes hold. **Amended** the same day by the owner's three
decisions on stage 1's result: it needs a machine, wider cuts stay as they
are, and moves in air go at the machine's fastest feed, which a machine may
limit ([below](#amended-a-machine-a-limit-and-air)). Brought onto main after
0.14.0, past the steering by the width of cut (decision 0073); its figures
below were measured before it, on the steering by the arc · **Milestone:**
after 0.14.0

## Question

Adaptive clearing holds the tool's side to a load, but where the material
is narrower than the load (the last ring along a wall, a fine level's
terrace, a strip a pass left) the side takes less, and by chip thinning
each tooth takes a thinner chip than at the load, at the same feed. Can such
a move be fed faster, and does that pay on a real machine?

## What the owner settled (2026-11-29)

1. The yardstick is the operation's own load, stepdown and feed, as the user
   set them, not a preset's reference cut.
2. The feed goes up only where the chip a tooth takes has fallen below what
   was set, that is on a cut narrower than the load, and only as far as
   brings it back. Never above it. A shallower cut is not fed faster: depth
   does not thin the chip. No feeding up to a bit maker's window.
3. Links by machine time are a later stage's.

## The rule

A pass at the load `L` takes `g(L)` of the chip load at its largest, where
`g(a) = 2 √(a/D · (1 − a/D))` under half the diameter `D` and 1 past it.
A side cut `ae` narrower takes `g(ae)`. So a cutting move is fed at

`feed = feed set · g(L) / g(ae)` where `g(ae) < g(L)`, and the feed set
otherwise,

no faster than the machine's top speed along X or Y where the setup's
machine says how it moves, and never under the feed set.

**What `g(ae)` is read from.** From the steering, as it makes the move, not
from the simulator's reading afterwards, which is the independent check.
The steering has the arcs of the tool's edge in material at every step it
tries (`Engaged`); a tooth at an angle `θ` from the way the tool goes takes
`cos θ` of the chip load, so the move's chip is the cosine of the angle in
material nearest straight ahead (`Engaged::lead`): `sin φ` on a side cut
`φ` from its flank, which is `g(ae)`, and all of it on material straight
ahead however narrow, which a width worked back from the arc would miss. It
is read at the move's start, half way and at its end, going the move's way,
and the most of the three is the move's. A pass's first move, the step on
to and off the material before and after a pass, and the ways along
material narrower than the tool (`take_small`) are not read, and stay at the
feed set; so do moves the steering found nothing ahead on, which are air.

**The steering's material is not exact, and the rule takes the worst of
it.** What the tool has swept is folded into the steering's material as a
region drawn round the path erring outward by its arc tolerance, half the
job's tolerance (`Region::around_polylines`). So what is left may stand up
to that much wider than the steering reads it: on the proof parts, at a
tolerance of 0.05 mm, 0.025 mm, a sixth of the light parts' 0.15 mm load.
The first form of the rule took the steering's width as it read it, and the
reading found raised moves over the chip set wherever the cut was thin
(below). The rule now takes each cut read `ae` wide as `ae` and that slack
(`with_slack`), which raises less, and on a fine enough raster none over.

**Not changed, whatever the setting:** entries (helixes, ramps, plunges),
slot laps, links, transitions, air, and any move as wide as the load or
wider. Nothing is slowed. It needs no flute count or spindle speed: the
rule is a ratio of chips at one spindle speed, so a tool that does not say
its flutes is fed from the cut as any other.

**The removal rate of a raised move is never over the load's.** It removes
`ae · feed set · g(L)/g(ae)` a minute against `L · feed set` at the load, and
`a / g(a)` grows with `a`, so it is under the load's everywhere under it
(`the_feed_from_the_cut_brings_the_chip_back_and_no_further` holds it at a
thousand widths each of six loads, under half the tool and past it).

## The setting

`feed_from_cut` on `adaptive` and `adaptive-2d` (docs/jobs.md), off by
default; its default cuts as files did without it, so the format-1 defaults
are recorded again under the same format. Not in the app in this stage. A
run with it says what it did in `AdaptiveReport::fed`: moves raised, at the
load or wider, air, not read, held to the machine, and the most a feed was
raised.

## How it was measured

The proof measurement (decision 0066), every proof part, the held jobs that
use adaptive clearing and a user's bowl (its job and model outside the
repository: ratios, counts and shares only), run twice on this branch: the
setting off, and on, each cut on a machine that moves as the owner's router
was fitted to move (decision 0053: 15 240 mm/min along X and Y, 7620 along
Z, 700 mm/s² each, a junction deviation of 0.006 mm), given to every job by
`CAMCRAFT_PROOF_MOTION`, so the scorecard is worked out on that machine too
and the feed is held to its top speed. The setting is turned on for every
adaptive operation by `CAMCRAFT_PROOF_FEED_FROM_CUT`, and the stage's
figures are written as a second table (`feed.md`).

With the setting off every program is the same as the scorecard's baseline
(decision 0069) but for the build named in its first line, with and without
the machine: 23 of 23. Each program was also timed by the owner's run-time
simulator, built in WSL apart from camcraft; it agrees with camcraft's plan
on that machine within 0.1 min on every one (its 20 s tool change taken
off).

`chip as asked` is the share of the time in material whose chip is within a
tenth of the chip load the feed set asks; `bite as set` within a tenth of
the chip a pass at the load takes at the feed set, the bite
(`Scorecard::bite_of`, below). `kept` is how much of the time the higher
feeds save at the feeds asked is saved on the machine: the rest is lost to
speeding up and slowing down on short moves.

| job | efficiency at the feeds asked % | on the machine % | on the machine, min | simulator, min | chip as asked % | bite as set % | cuts over the limit | program kB | feed words | saved at the feeds asked / on the machine, s (kept %) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| rib-comb | 24.1 → 24.1 | 23.2 → 23.2 | 0.56 → 0.55 | 0.57 → 0.57 (−0.3%) | 68.8 → 68.8 | 24.8 → 24.8 | 0 → 0 | 22 → 22 | 4 → 66 | 0.0 / 0.1 |
| fin | 42.9 → 43.5 | 41.2 → 41.5 | 3.91 → 3.88 | 3.92 → 3.89 (−0.8%) | 3.2 → 3.2 | 93.7 → 96.3 | 0 → 0 | 178 → 193 | 50 → 1900 | 3.2 / 1.7 (53) |
| taper | 61.4 → 63.4 | 60.5 → 62.0 | 0.58 → 0.56 | 0.59 → 0.57 (−2.3%) | 2.4 → 2.5 | 87.4 → 95.8 | 0 → 0 | 22 → 26 | 2 → 473 | 1.0 / 0.8 (80) |
| free-ring | 81.6 → 81.7 | 77.9 → 77.9 | 0.61 → 0.61 | 0.62 → 0.62 (−0.3%) | 26.4 → 26.4 | 70.5 → 70.5 | 8 → 8 | 30 → 30 | 2 → 89 | 0.0 / 0.0 |
| busy-level | 33.5 → 35.1 | 29.6 → 30.0 | 12.43 → 12.27 | 12.45 → 12.28 (−1.3%) | 1.8 → 2.0 | 74.4 → 76.7 | 0 → 0 | 931 → 1061 | 4 → 17063 | 28.5 / 9.8 (34) |
| light-pocket | 38.9 → 39.0 | 37.1 → 37.1 | 7.07 → 7.06 | 7.08 → 7.07 (−0.1%) | 5.3 → 5.3 | 57.3 → 57.5 | 15 → 15 | 333 → 336 | 13 → 463 | 1.2 / 0.3 (25) |
| light-outside | 111.0 → 111.3 | 110.0 → 110.1 | 3.01 → 3.00 | 3.02 → 3.02 (−0.1%) | 0.0 → 0.0 | 29.3 → 29.4 | 23 → 23 | 165 → 166 | 4 → 106 | 0.4 / 0.2 (50) |
| pocket-10 | 31.8 → 32.2 | 30.1 → 30.2 | 2.18 → 2.17 | 2.19 → 2.18 (−0.3%) | 14.9 → 15.0 | 69.4 → 70.1 | 0 → 0 | 89 → 92 | 5 → 469 | 1.6 / 0.4 (25) |
| pocket-40 | 19.1 → 19.9 | 18.2 → 18.4 | 0.90 → 0.89 | 0.91 → 0.90 (−1.6%) | 80.8 → 87.0 | 81.4 → 87.4 | 0 → 0 | 24 → 28 | 5 → 603 | 1.9 / 0.8 (42) |
| full-pocket | 10.3 → 10.5 | 9.6 → 9.7 | 0.68 → 0.68 | 0.69 → 0.69 (−0.5%) | 83.9 → 86.6 | 83.9 → 86.6 | 0 → 0 | 12 → 14 | 9 → 181 | 0.5 / 0.3 (60) |
| full-sheet | 44.6 → 44.8 | 52.3 → 52.4 | 2.03 → 2.02 | 2.04 → 2.04 (−0.2%) | 51.9 → 51.9 | 28.5 → 28.5 | 1071 → 1071 | 262 → 267 | 4 → 659 | 0.8 / 0.2 (25) |
| gentle-circle | 47.0 → 47.9 | 43.9 → 43.9 | 4.69 → 4.69 | 4.71 → 4.70 (−0.1%) | 12.6 → 12.6 | 72.0 → 72.4 | 4 → 4 | 203 → 222 | 2 → 2500 | 5.0 / 0.3 (6) |
| chorded-rounded | 27.3 → 28.4 | 26.7 → 27.4 | 2.81 → 2.73 | 2.82 → 2.74 (−2.6%) | 13.1 → 13.7 | 69.8 → 78.6 | 0 → 0 | 100 → 110 | 10 → 1311 | 6.8 / 4.4 (65) |
| narrow-channel | 28.6 → 29.6 | 22.5 → 22.7 | 1.51 → 1.49 | 1.52 → 1.50 (−1.1%) | 58.4 → 59.5 | 4.2 → 5.2 | 0 → 0 | 100 → 112 | 8 → 1613 | 2.3 / 1.0 (43) |
| tiny | 50.2 → 58.4 | 47.2 → 52.8 | 0.12 → 0.10 | 0.12 → 0.11 (−9.3%) | 2.8 → 3.3 | 48.4 → 80.6 | 0 → 0 | 5 → 6 | 2 → 158 | 0.9 / 0.7 (78) |
| large | 38.2 → 38.7 | 38.0 → 38.2 | 20.54 → 20.40 | 20.54 → 20.41 (−0.6%) | 95.7 → 97.7 | 96.4 → 98.3 | 0 → 0 | 952 → 975 | 5 → 3025 | 14.3 / 7.9 (55) |
| slope | 71.6 → 75.1 | 70.6 → 73.6 | 5.04 → 4.83 | 5.05 → 4.85 (−4.0%) | 1.4 → 1.5 | 79.3 → 97.2 | 0 → 0 | 277 → 323 | 4 → 5773 | 13.8 / 12.1 (88) |
| slope-hair | 68.6 → 76.9 | 67.8 → 75.5 | 5.20 → 4.67 | 5.22 → 4.69 (−10.2%) | 1.4 → 4.4 | 80.0 → 96.9 | 0 → 0 | 288 → 318 | 4 → 3900 | 33.6 / 31.9 (95) |
| dish | 54.8 → 56.7 | 53.9 → 55.3 | 2.41 → 2.35 | 2.42 → 2.36 (−2.5%) | 85.0 → 92.9 | 87.4 → 95.3 | 0 → 0 | 97 → 110 | 11 → 1585 | 4.8 / 3.6 (75) |
| ops-3d | 46.1 → 50.9 | 44.4 → 48.0 | 3.19 → 2.94 | 3.20 → 2.96 (−7.7%) | 68.7 → 89.6 | 70.2 → 91.6 | 0 → 0 | 138 → 166 | 16 → 3589 | 17.7 / 14.6 (82) |
| slotted | 83.7 → 85.9 | 81.4 → 83.0 | 3.05 → 2.99 | 3.06 → 3.00 (−2.0%) | 48.6 → 49.8 | 36.6 → 45.1 | 48 → 48 | 139 → 148 | 9 → 1172 | 4.6 / 3.6 (78) |
| a user's bowl | 49.5 → 55.7 | 49.1 → 55.0 | 30.92 → 27.59 | 30.93 → 27.60 (−10.8%) | 66.8 → 98.3 | 67.9 → 98.4 | 0 → 0 | 1206 → 1354 | 82 → 18767 | 206.3 / 199.6 (97) |

The cavity left is not cut, and is left out. All together: 113.7 → 108.7 min
on the simulator (−4.3%).

### The chip over what was set

Against the chip load set, no job's share over grows but the bowl's, 0.0%
to 0.2% of its time in material, read on its run's raster. Against the
bite, the raised moves' time over it by more than a tenth, read on the
raster the scorecard reads at:

| job | raised, share of time in material % | of it as set % | over, s |
|---|---:|---:|---:|
| a user's bowl | 28.2 | 96.5 | 4.63 (0.03 on a raster three times finer) |
| slope-hair | 19.2 | 88.6 | 1.61 (0.01 on a raster three times finer) |
| large | 3.5 | 61.4 | 0.10 |
| light-pocket | 1.8 | 7.4 | 0.03 |
| full-sheet | 0.2 | 25.4 | 0.01 |
| busy-level | 27.2 | 63.3 | 0.01 |
| every other | | | 0 |

It is not zero on every job, read at the scorecard's raster, and what is
left is the raster's: the scorecard's cell is sized to read the target's arc
to a tenth (decision 0069), and the raised cuts are the thinnest the path
makes, a few cells wide or less, whose edge the reading puts up to a cell
out. Read again on a raster about three times finer (0.042 mm, as fine as
16 million cells allow over the bowl's ground, and 0.018 mm on slope-hair),
the bowl's went from 4.63 to 0.03 s and slope-hair's from 1.61 to 0.01 s.
Without the slack (below) the bowl's went 9.5, 2.9 and 1.1 s on rasters of
0.124, 0.062 and 0.042 mm, falling with the cell. A known case
shows it (`a_sliver_fed_from_the_cut_reads_its_bite_as_the_raster_resolves_it`):
a pass a twentieth of the load wide, fed 3.9 times faster, reads its
largest chip 1.165, 1.147, 1.094 and 1.041 of the bite on cells of 0.05,
0.025, 0.0125 and 0.00625 mm. Those that are left on the finest raster
these jobs could be read at are a few moves under a millimetre long at the
bowl's bottom level, read 1.6 to 2.8 times the bite there; not traced.

The time over the bite on all moves is as it was (entries, slots and wider
cuts, unchanged) but for what the raised moves add, above; as a share of
the time in material it grows a little on some jobs (the held slotted job's
48.8% to 50.0%) only because the raised moves take less time.

### First form: the steering's width as read

Taken as the steering read it, without the slack, the raised moves' time
over the bite was 19.8 s on the light pocket, 10.1 s on the light outside,
9.6 s on slope-hair and 9.5 s on the bowl, and a raster four times finer
brought it down only part way: read against the finer reading, the cuts
the steering read 0.1 mm wide (slope-hair) read 0.03 mm wider, the same on
the light outside's at the load, about the swept region's arc tolerance.
That is the slack the rule now takes. Reading the chip half way along a
move as well as at its ends changed under 30 moves a job; it is kept, as a
move is a chord of a way round and bites deepest half way.

It is the fault decision 0069 names, found apart from it: what a pass has
swept is taken out of the steering's material grown by half the tolerance,
so the light outside's passes take 0.175 mm where the load is 0.15. While
that stands, the rule must take it; mended in the steering, the slack
would go with it, and the same moves would be raised further.

## What it shows

- **It pays on the parts where cuts are thinner than the load for a long
  time, and not elsewhere.** On the machine: a user's bowl 10.8% faster
  (30.9 to 27.6 min), slope-hair 10.2%, the tiny part 9.3%, the held 3D
  part 7.7%, the slope 4.0%; the rest 0% to 2.6%. Efficiency on the machine
  rises on 18 of 22 jobs and falls on none; on the bowl from 49.1% to
  55.0%. The bowl's raised moves are its fine levels' terraces and the last
  ring of each area along the wall (pictures in the stage's notes).
- **The short moves lose much of it on some parts.** Of the time the higher
  feeds save at the feeds asked, the machine keeps 97% on the bowl and 82%
  to 95% on the 3D parts, but 34% on the busy level and 6% on the gentle
  circle, whose raised moves are short and scattered, and the machine does
  not reach their feed.
- **The program grows.** Every raised move carries its own feed word: the
  bowl's program has 18 767 feed words where it had 82, and is 12% longer
  (1.35 MB). No controller's block rate was measured; the owner's simulator
  plans them as the router does.
- **Nothing else moves.** The cuts over the limit, the largest cut, what is
  left and the skin are the path's and are the same.

## The two figures for the owner's next decisions (arithmetic only)

Computed on the programs with the setting on, on the same machine, nothing
of them posted.

**(a) Moves cut wider than the load.** Every feeding move whose chip at its
most, as the run read it, is over the bite by more than a tenth, and the
time a feed holding it to the bite would cost (each such move fed at
`feed set · bite / its chip`, no faster than it was):

| job | moves | of them entries | their time on the machine, s | holding them to the bite costs, s |
|---|---:|---:|---:|---:|
| light-pocket | 14 487 | 17 | 305.4 | +108.4 |
| light-outside | 6346 | 0 | 146.7 | +27.6 |
| slotted | 1854 | 1391 | 76.6 | +18.3 |
| pocket-10 | 413 | 13 | 17.4 | +9.8 |
| full-sheet | 2196 | 40 | 25.7 | +6.2 |
| gentle-circle | 583 | 18 | 28.0 | +5.5 |
| narrow-channel | 645 | 57 | 40.9 | +5.3 |
| rib-comb | 868 | 0 | 22.0 | +3.0 |
| chorded-rounded | 73 | 13 | 15.4 | +2.3 |
| free-ring | 351 | 1 | 14.2 | +1.8 |
| busy-level | 2449 | 0 | 25.0 | +0.6 |
| fin, slope, slope-hair, taper, tiny | 10 to 152 | 0 | 0.1 to 2.5 | +0.2 or less |
| a user's bowl, dish, ops-3d, large, the pockets at 40% and a full slot | 0 | | | 0 |

All together +189 s, 58% of it the light pocket, whose load is a fortieth
of the tool, so that any slot lap or helix is many times its bite. The
bowl has none: its load is 28% of its tool, where a full slot takes 1.11 of
the bite, inside the tenth. Read at each job's own raster, so the light
parts' figures carry the raster's error above.

**(b) Air at the machine's fastest feed.** Every feeding move the run read
wholly in air fed at 15 240 mm/min, the X and Y top speed:

| job | air moves | of them entries | their time on the machine, s | saved on the machine, s |
|---|---:|---:|---:|---:|
| large | 187 | 7 | 202.8 | −154.5 |
| a user's bowl | 1153 | 739 | 127.3 | −80.4 |
| gentle-circle | 355 | 3 | 104.7 | −49.8 |
| light-pocket | 461 | 7 | 108.6 | −48.5 |
| busy-level | 2230 | 2 | 208.2 | −48.3 |
| chorded-rounded | 119 | 10 | 42.2 | −26.1 |
| fin | 263 | 25 | 35.1 | −21.4 |
| pocket-10 | 135 | 7 | 35.3 | −17.5 |
| every other | | | | −0.1 to −14.8 |

All together −551 s, about 8% of the whole on the machine. Much of the
bowl's is down its helixes in air above the material, which go at the Z
top speed at most.

## What it could not show

- **A real cut.** Nothing has been cut with it. Whether a raised thin cut
  leaves a worse wall, and whether the machine minds a feed word every
  millimetre, are not known.
- **The thinnest raised cuts, by the independent reading**, at the
  scorecard's raster (above): the reading there cannot tell a cut a cell
  wide from one a third of a cell. They read under the bite only on rasters
  finer than a run's.
- **Force and the bit's bending**, as decision 0069 says: a raised cut takes
  the load's chip over less of the edge, so less force than the load's; not
  modelled.
- **Where the steering's material errs other than by the swept region's
  tolerance.** None was found on these jobs; the slack covers only that.
- **The scorecard's baseline as now on the scorecard's branch.** Its last
  commit (32395ef) measures the skin otherwise; this stage's figures were
  taken on the commit before it, and none of them is the skin's.
- **A machine that is not the owner's.** The cap is the setup's machine's
  fastest feed, its top speed unless it says less; without a machine
  nothing is fed from the cut (amended, below). With the router's, the
  largest raise on these jobs was 9.4 times the feed set, on one of the
  bowl's moves held at its top speed; on every other job 7.3 times or less.

## Amended: a machine, a limit, and air

The owner read stage 1's result and decided, 2026-11-29:

1. **The setting does nothing unless the setup has a machine.** No raise is
   left uncapped. Where `feed_from_cut` is on and the setup's machine does
   not say how it moves, every feed is as set, and the run says so in one
   line: "feed from the cut is on, but the setup's machine does not say how
   it moves, so every feed is as set: give the setup a machine with its top
   speeds to feed from the cut".
2. **Cuts wider than the load stay as they are,** for the entries stage.
3. **Moves in air go at the machine's fastest feed, with a way to limit
   it:** "if a machine is not super rigid moving full speed then stopping
   can be jerky."

### One limit, on the machine

A machine may say `fastest_feed`, the fastest feed a program may ask of it
outside rapids, in mm/min (docs/jobs.md, "How a machine moves"); left out,
the slower of its X and Y top speeds, no faster than its rapids already go.
It caps both kinds of move fed from the cut, the thin cuts and the air, and
each axis's share of a move is held to that axis's top speed too
(`Speeds::along`): a move down at 45° on the router goes no faster than
`√2 · 7620`. A user whose machine jolts lowers that one number.

### Which moves are air

Only a move of the operation's own path whose being in air the steering's
books vouch for, as the chip is read from them, the run's reading being the
independent check. In this stage that is **the stretch of each leg of a way
a pass is stayed down to by**, at its level, along which the tool's whole
circle, grown by the slack (half the job's tolerance), meets:

- **no material as it may stand** (`Clearing::may_stand`). The steering's own
  record of the material cannot vouch for air, and the first form of this,
  which used it, was wrong (below). What has been swept is drawn there
  erring outward by the slack, so a ridge narrower than twice the slack
  left between two passes is gone from it and still stands. So, fed from the
  cut, each level keeps a second record beside it, with every sweep drawn a
  slack narrower than the tool and erring outward by no more than that, so
  never past what the tool swept: more material than stands, never less.
  It is kept only where what stands as the level starts is known exactly:
  not with rest machining, whose material is the operations before it as
  they were read. At a fine or flat level it takes out only the passes and
  ramps of the levels below, not the ways they stay down by, which a pass
  cut out of the order it was found in is lifted to instead (measured again
  so: the same 249 moves, none meeting material).
- **nothing the steps cut off a pass swept** (`Clearing::ghosts`): a pass's
  end in air, or taking nothing, is cut off it, but its steps were taken
  out of both records as it went, so what they swept may still stand.
- **none of the part**, which stands beyond the room the tool may be in,
  known to the job's tolerance: so the stretch keeps the tolerance and the
  slack inside the room's edge.

A way starts where a pass left the material and ends where the next meets
it, so its ends are never in air: the stretch is found by halving from the
leg's middle toward each end, then held to the rule exactly along its
length, and the leg is written as three moves on one line, the stretch at
the machine's fastest and its ends at the feed set. A way that is lifted,
or that rises from somewhere other than where it was found from, is not
vouched; nor are a pass's own moves (the gaps a pass crosses in air are a
tool's radius long at most), entries, nor the linker's links.

### The proof that it is safe

Every move fed as air, on every proof part, held job and a user's bowl,
setting on, read by the run's reading on the scorecard's raster and again on
a raster three times finer (`air.txt` of the proof measurement):

| form of the rule | jobs with a move fed as air that met material | what it met |
|---|---|---|
| the steering's record, the circle grown by the slack, whole legs and a pass's moves | 8 | all ways across along the part's walls, removing 0.001 to 0.3 mm³ each, slivers a few thousandths of a millimetre thick |
| and kept off the room's edge by the slack | 2 (5 moves) | ways across, 2 to 3 µm slivers, where a pass's cut-off end had swept |
| and off what cut-off ends swept, by twice the tool | 0, and no move fed as air at all | every way starts where a pass's end was cut off |
| a stretch of each leg, not the whole | 2 (2 moves) | a free ring's on the coarse raster only; the held slotted job's on both, a single cell column at each, a ridge between two passes the record had lost |
| against the material as it may stand, the circle not grown | 1 (1 move) | the held slotted job, one cell column at each raster: the stretch's end touching |
| **the rule above** | **0** | **no move fed as air met material, on either raster, on any job** |

So the rule as built finds 249 moves in air over all the jobs, and none of
them meets material on either reading. That none does at the scorecard's
raster and at one three times finer is what is shown; that none would on a
real machine is not (a machine's stock is not a raster, and its walls are
not the part to the micrometre).

### What it does

Off / thin cuts raised (stage 1) / thin cuts and air / the same with the
machine's fastest feed at 7620 mm/min, half the router's top speed; the
owner's simulator, its tool change taken off:

| job | simulator, min | efficiency on the machine % | air moves | air saved on the machine, s | program kB | feed words |
|---|---|---|---:|---|---|---|
| rib-comb | 0.57 / 0.57 / 0.56 / 0.56 | 23.2 / 23.2 / 23.5 / 23.5 | 2 | 0.4 / 0.4 | 22 / 22 / 22 / 22 | 4 / 66 / 70 / 70 |
| fin | 3.92 / 3.89 / 3.87 / 3.87 | 41.2 / 41.5 / 41.7 / 41.7 | 6 | 1.1 / 1.1 | 178 / 193 / 193 / 193 | 50 / 1900 / 1912 / 1911 |
| taper | 0.59 / 0.57 / 0.57 / 0.57 | 60.5 / 62.0 / 62.0 / 62.0 | 0 | - | 22 / 26 / 26 / 26 | 2 / 473 / 473 / 473 |
| free-ring | 0.62 / 0.62 / 0.62 / 0.62 | 77.9 / 77.9 / 77.9 / 77.9 | 0 | - | 30 / 30 / 30 / 30 | 2 / 89 / 89 / 89 |
| busy-level | 12.45 / 12.28 / 12.28 / 12.28 | 29.6 / 30.0 / 30.0 / 30.0 | 0 | - | 931 / 1061 / 1061 / 1059 | 4 / 17063 / 17063 / 16925 |
| light-pocket | 7.08 / 7.07 / 6.96 / 6.96 | 37.1 / 37.1 / 37.7 / 37.7 | 46 | 6.7 / 6.7 | 333 / 336 / 339 / 339 | 13 / 463 / 555 / 555 |
| light-outside | 3.02 / 3.02 / 3.02 / 3.02 | 110.0 / 110.1 / 110.1 / 110.1 | 0 | - | 165 / 166 / 166 / 166 | 4 / 106 / 106 / 106 |
| pocket-10 | 2.19 / 2.18 / 2.14 / 2.14 | 30.1 / 30.2 / 30.7 / 30.7 | 16 | 2.3 / 2.3 | 89 / 92 / 93 / 93 | 5 / 469 / 501 / 501 |
| pocket-40 | 0.91 / 0.90 / 0.88 / 0.88 | 18.2 / 18.4 / 18.8 / 18.8 | 6 | 0.9 / 0.9 | 24 / 28 / 28 / 28 | 5 / 603 / 615 / 607 |
| full-pocket | 0.69 / 0.69 / 0.69 / 0.69 | 9.6 / 9.7 / 9.7 / 9.7 | 0 | - | 12 / 14 / 14 / 14 | 9 / 181 / 181 / 181 |
| full-sheet | 2.04 / 2.04 / 1.94 / 1.94 | 52.3 / 52.4 / 55.1 / 55.1 | 41 | 6.0 / 6.0 | 262 / 267 / 270 / 270 | 4 / 659 / 741 / 741 |
| gentle-circle | 4.71 / 4.70 / 4.69 / 4.69 | 43.9 / 43.9 / 44.0 / 44.0 | 7 | 0.5 / 0.5 | 203 / 222 / 223 / 223 | 2 / 2500 / 2514 / 2513 |
| chorded-rounded | 2.82 / 2.74 / 2.64 / 2.64 | 26.7 / 27.4 / 28.5 / 28.5 | 30 | 6.4 / 6.4 | 100 / 110 / 111 / 111 | 10 / 1311 / 1371 / 1371 |
| narrow-channel | 1.52 / 1.50 / 1.50 / 1.50 | 22.5 / 22.7 / 22.7 / 22.7 | 0 | - | 100 / 112 / 112 / 112 | 8 / 1613 / 1613 / 1613 |
| tiny | 0.12 / 0.11 / 0.11 / 0.11 | 47.2 / 52.8 / 52.8 / 52.8 | 0 | - | 5 / 6 / 6 / 6 | 2 / 158 / 158 / 158 |
| large | 20.54 / 20.41 / 19.24 / 19.29 | 38.0 / 38.2 / 40.6 / 40.5 | 64 | 70.2 / 67.2 | 952 / 975 / 979 / 979 | 5 / 3025 / 3153 / 3151 |
| slope | 5.05 / 4.85 / 4.84 / 4.84 | 70.6 / 73.6 / 73.6 / 73.6 | 8 | 0.2 / 0.2 | 277 / 323 / 323 / 323 | 4 / 5773 / 5789 / 5789 |
| slope-hair | 5.22 / 4.69 / 4.68 / 4.68 | 67.8 / 75.5 / 75.6 / 75.6 | 7 | 0.2 / 0.2 | 288 / 318 / 318 / 318 | 4 / 3900 / 3914 / 3911 |
| dish | 2.42 / 2.36 / 2.35 / 2.35 | 53.9 / 55.3 / 55.5 / 55.5 | 6 | 0.4 / 0.4 | 97 / 110 / 110 / 110 | 11 / 1585 / 1597 / 1597 |
| ops-3d | 3.20 / 2.96 / 2.95 / 2.95 | 44.4 / 48.0 / 48.2 / 48.2 | 3 | 0.6 / 0.6 | 138 / 166 / 166 / 166 | 16 / 3589 / 3595 / 3571 |
| slotted | 3.06 / 3.00 / 2.98 / 2.98 | 81.4 / 83.0 / 83.4 / 83.4 | 7 | 0.9 / 0.9 | 139 / 148 / 148 / 148 | 9 / 1172 / 1186 / 1186 |
| a user's bowl | 30.93 / 27.60 / 27.60 / 27.60 | 49.1 / 55.0 / 55.0 / 55.0 | 0 | - | 1206 / 1354 / 1354 / 1353 | 82 / 18767 / 18767 / 18662 |

All together, on the simulator: 113.7, 108.7, 107.1 and 107.2 min. The chip
over the bite on raised moves is stage 1's on every job (raised thin cuts
are the same moves); what is over on the bowl and slope-hair at the
scorecard's raster is the raster's, as above.

- **Air saves 97 s over every job, where stage 1's arithmetic said 551 s,
  and nothing on the bowl, where it said 80 s.** That arithmetic took every
  move the reading found in air; most of the bowl's were down its entries
  (739 of 1153), which this stage does not feed, and the rest the linker's
  links, which lift, and ways along the part's walls, which the books cannot
  vouch: 86 ways stay down on the bowl. Of the 97 s, 70 s are the large
  part's.
- **The limit works and costs little here.** With the machine's fastest feed
  at 7620 mm/min, no feed in any program is over it (the highest F is 7620;
  at the router's own it is 15 240), and the total is 0.1 min more: the air
  stretches are short, and few reach half the top speed before slowing; the
  large part loses 3 of its 70 s.
- **The plan slows before the cut.** On every job, every move fed as air
  that is followed by one at a lower feed ends, in camcraft's plan of it on
  the machine, at or under the next move's feed: none enters faster. For
  example, a stretch of the large part's at 15 240 mm/min goes 5045 mm/min half way
  and 1160 at its end, into a cut at 1500; at the limit of 7620 one reaches
  7620 half way and ends at 773. A short one reaches 4000 to 5000 at most.
- **What it costs to work out.** The second record of the material is cut
  as the first is; the runs' generation took longer with it (the bowl's
  120 to 156 s, with other work on the machine at the time; not measured
  apart).

## Tests

- `camcraft-geom` `engagement::tests::the_lead_is_chip_thinning`: `sin φ`
  on walls 0.075 to 4.5 mm in, one in a slot, on a sliver straight ahead,
  none behind.
- `strategy::adaptive::tests::the_feed_from_the_cut_brings_the_chip_back_and_no_further`:
  half the load raised by `g(L)/g(L/2)` (1.309 at a quarter of a 6 mm
  tool), at the load and twice it not, air not; the slack; the removal rate
  never over the load's.
- `strategy::adaptive::tests::fed_from_the_cut_only_cutting_moves_change_and_only_up`:
  a block's roughing, on and off: the same moves, only cutting feeds
  change, none slower or past the machine's.
- `load::tests_score::a_thin_pass_fed_from_the_cut_takes_the_loads_chip`:
  read back by the scorecard, the raised half-load pass takes the bite as
  set, the pass at the load is not raised and takes it, twice the load is
  not raised and reads over; the raised pass removes less a minute.
- `load::tests_score::a_sliver_fed_from_the_cut_reads_its_bite_as_the_raster_resolves_it`.
- `strategy::adaptive::tests::fed_from_the_cut_with_no_machine_changes_nothing`:
  on, with no machine, the same program as off, and nothing told.
- `strategy::adaptive::tests::the_fastest_feed_caps_thin_cuts_and_air`: at a
  fastest feed of 1500 mm/min every cut and way across is at or under it,
  thin cuts held to it and air at it; Z's share held to its own top speed.
- `strategy::adaptive::tests::a_move_whose_circle_grazes_material_is_not_air`:
  material a hair inside the tool's circle, or round its end, and a room's
  edge within the tolerance, keep a move from being air.
- `strategy::adaptive::tests::fed_from_the_cut_only_cutting_moves_and_ways_across_change_and_only_up`
  now also holds the ways across: cut in three on their own line where their
  middle is air, the moves fed as air those the report names.

## Amended: a cut over the load fed slower, always (2026-11-30)

The owner asked for what adaptive clearing gets wrong to be made harmless.
A cut that takes more than the load is now fed slower, the same rule as the
feed from the cut turned downward: **a cutting move that takes more than the
load along itself is fed at `feed set · load / width`**, so it removes no
more a minute than a pass at the load. It only ever lowers a feed, so it
needs no machine and no setting, and is on for every adaptive operation, 3D
and 2D. The path is the same; only feed words change.

### Read in the generator, not from the simulator

The run's reading of what the tool meets (decision 0054) is not made on
every run that posts a program, and costs real time where it is:

| run | reads what the tool meets | what it costs |
|---|---|---|
| the app | every run | a quarter to three quarters more (decision 0056) |
| `camcraft job` | only with `--chips` | +11% to +54% on the held jobs (decision 0054) |
| `camcraft post` | never | |

It would also have the feeds rewritten after the material is cut, and it
reads a single move noisily (one move's removal is a whole cell's worth
however short the move). The width where a step ends, which the steering
holds (decision 0073), is no reading of what the step cut: on the free ring
a 0.6 mm step turned hard in ends 1.56 mm wide and cuts 3.13 mm of
cross-section over its length.

So the generator reads it, once for each move it takes, as it takes it:
**the area the move newly takes out of the level's record of the material,
over its length** (`Clearing::width_along`), the record's material less what
the pass has swept so far, the move's own sweep drawn as the record draws a
sweep. A move no longer than the arc tolerance the record is drawn to cannot
be read alone (the record cannot tell so short a move from the disc the tool
stands in, and a sliver of its drawing over so short a length reads as a
wide cut): it is read together with the moves after it, until their stretch
is longer than that tolerance or the pass or way ends, and every move of the
stretch takes the stretch's feed (`stretched`). No new number: the tolerance
is the reading's own resolution. The record's sweeps are grown by half the
tolerance, so the reading may be a little high, the safe side, and a move's
mean hides a worse stretch inside it.

**What it reaches:** each step of a pass, and each move of a way along
material narrower than the tool (`take_small`), read against the record as
it stands, each move taken out before the next. **What it does not:**
entries (a helix's turn or a slot's or ramp's lap cuts the tool's width by a
lap's depth, which decision 0072 already holds to a pass's cross-section;
the level's width against the load does not measure it); the ways a pass is
stayed down to by, which are routed off the record's material, so the record
would read nothing on them; and the linker's links. A stay can still cut:
on the light outside the hardest stretch the scorecard finds, 7.95 times the
set cut's removal a minute and the same on main, is a way stayed down along
at X−18.05 Y10.22 Z0 through a ridge the record counts as gone. That is
decision 0069's half-tolerance fault showing in a link; the slowing does not
reach it.

The feed from the cut, raising, still reads the chip ahead of the tool
(`Engaged::lead`), not this width: material straight ahead takes the whole
chip however narrow it is, which a width would miss and raise.

### Measured

The proof measurement on every proof part, the held jobs, a user's bowl and
a user's part (its job and model outside the repository; ratios and counts
only), on main (`31003f5`) and with the slowing, the feed from the cut off
and on (the owner's router's motion given to every job); the owner's machine
model timing each program. "Hardest" is the scorecard's most removed a
minute over a stretch against the set cut's (decision 0069).

| job | hardest × set, main → this | moves slowed | lowest feed % of set | efficiency %, main → off → on | on the machine, s: main / off / on |
|---|---|---|---|---|---|
| rib-comb | 0.79 → 0.77 | 154 | 56 | 23.0 → 22.8 → 23.4 | 55.9 / 56.0 / 55.6 |
| fin | 0.93 → 0.68 | 4797 | 52 | 42.0 → 41.2 → 41.9 | 261.6 / 266.2 / 263.8 |
| taper | 1.13 → 1.03 | 478 | 80 | 59.9 → 59.0 → 60.9 | 56.5 / 57.0 / 56.2 |
| free-ring | 1.18 → 1.03 | 771 | 51 | 77.6 → 75.7 → 75.7 | 59.0 / 59.8 / 59.8 |
| busy-level | 0.85 → 0.77 | 7865 | 62 | 33.8 → 33.5 → 34.9 | 747.3 / 753.5 / 744.1 |
| light-pocket | 11.41 → 1.39 | 3386 | 21 | 26.3 → 26.2 → 26.8 | 637.2 / 639.0 / 630.8 |
| light-outside | 7.95 → 7.95 | 6897 | 55 | 110.8 → 92.8 → 92.9 | 200.8 / 235.7 / 235.5 |
| pocket-10 | 0.83 → 0.79 | 276 | 77 | 24.5 → 24.5 → 25.6 | 186.7 / 186.7 / 183.6 |
| pocket-40 | 0.81 → 0.81 | 4 | 99 | 17.9 → 17.9 → 19.1 | 77.8 / 77.8 / 76.2 |
| full-pocket | 0.83 → 0.83 | 116 | 99 | 10.3 → 10.3 → 10.5 | 61.4 / 61.4 / 61.2 |
| full-sheet | 15.26 → 9.01 | 8480 | 57 | 44.4 → 43.6 → 47.4 | 142.1 / 144.9 / 138.8 |
| gentle-circle | 1.48 → 1.01 | 796 | 55 | 46.7 → 46.5 → 47.6 | 302.1 / 303.3 / 302.2 |
| chorded-rounded | 0.94 → 0.85 | 218 | 80 | 25.3 → 25.3 → 28.1 | 201.2 / 201.5 / 190.2 |
| narrow-channel | 0.92 → 0.56 | 1458 | 92 | 27.5 → 27.5 → 28.4 | 113.6 / 113.6 / 112.8 |
| tiny | 1.05 → 0.99 | 77 | 79 | 50.3 → 49.7 → 59.2 | 27.5 / 27.6 / 26.8 |
| large | 0.83 → 0.68 | 29870 | 95 | 38.2 → 37.7 → 40.9 | 1254.2 / 1270.5 / 1191.4 |
| slope | 1.14 → 1.04 | 5298 | 80 | 71.5 → 70.3 → 74.0 | 323.4 / 328.4 / 315.7 |
| slope-hair | 1.14 → 1.04 | 6857 | 80 | 68.4 → 67.1 → 75.3 | 333.4 / 339.5 / 307.3 |
| dish (held) | 1.01 → 0.94 | 1752 | 82 | 55.1 → 54.5 → 56.7 | 164.4 / 165.9 / 162.0 |
| ops-3d (held) | 0.93 → 0.85 | 1970 | 82 | 46.1 → 45.7 → 50.8 | 211.9 / 213.4 / 198.1 |
| slotted (held) | 1.24 → 1.02 | 1437 | 58 | 61.5 → 61.1 → 64.0 | 268.5 / 269.9 / 261.9 |
| a user's bowl | 0.93 → 0.91 | 5246 | 82 | 49.4 → 49.3 → 55.4 | 1878.8 / 1882.7 / 1683.3 |
| a user's part | 2.23 → 0.78 | 3550 | 60 | 35.8 → 35.7 → 37.5 | 1643.1 / 1644.2 / 1627.9 |

- **No coordinate moves.** With the feed from the cut off, every one of the
  24 programs has main's coordinates line for line, and no feed is higher
  than main's. One line more holds only a feed: on the fin a move 0.0001 mm
  long, too short for the post to state, is read with the move after it and
  takes its feed, which the post writes on that line.
- **The lowest feed in any program** is 20.6% of the feed set: the light
  pocket's corner, two moves 0.02 and 0.011 mm long just after the linker's
  plunge there (X−11.995 Y6.995 Z5), read together as one stretch 0.73 mm
  wide, at F309 of F1500.
- **What it costs.** On the machine model, 1.0% over every job (9228 s to
  9319 s), most of it the light outside's 34.9 s (+17%): at a load of 0.15
  mm its passes took 0.175 mm, decision 0069's half-tolerance fault, and
  were 111% efficient; they are now held to the load. With the feed from the
  cut on as well, 3.5% less than main (8905 s), a user's bowl 10.4% less.
  Programs grow up to 28% (the large part's, every slowed move its own feed
  word). Working the reading out took the runs 5.9% longer in all (224 s to
  238 s, one run each, with other work on the machine), the most on the busy
  level (+46%) and the large part (+26%).
- **The judge's own error on the gentle circle.** Its two bites over the
  limit are slowed to F832 and F839: the generator reads them 2.17 and 2.14
  mm wide; the scorecard reads 2.52 and 2.47, about 15% more, so by it they
  still remove 1.16 and 1.15 times the set cut's a minute. The trace of
  those places on main (scratch notes, not in the repository) found the
  scorecard 13 to 14% above an exact reading there. Taken as the reading's
  error, not the slowing's.
- **The light pocket's corner, where the two readings disagree.** The
  scorecard reads the stretch above at 4.07 times the limit, 1.68 times the
  set cut's removal at its new feed; the generator 0.73 mm. Its bite is 0.03
  mm of travel, under the eight cells of the raster the scorecard reads a
  cut over; neither is tuned to the other.
- **The full sheet**: read on a raster coarser than its load asks, its limit
  is not known either way (decision 0069).
- **Its two bites over the limit on the free ring** are slowed to F769 and
  read by the scorecard at 1.06 times the set cut's removal.

**The air proof since the merge.** With the feed from the cut on, one move
fed as air met material, on the held slotted job: a way across at Z7 from
X15.86 Y22.22 to X−19.64 Y24.69 removed 0.0088 mm³ on the run's raster
(0.0418 mm), one cell's column 5 mm deep, where on the branch it was built
on (before the steering by the width of cut) no move fed as air met any.
Not traced: whether it is the same half-tolerance over-sweep or the raster's
edge.
