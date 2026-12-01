# 0067 — The grain finish

**Status:** accepted, 2026-11-29, the owner having seen the trial and asked for it built; offered in the app (`camcraft_core::job::REVIEWED`) · **Milestone:** 0.14.0

## Question

The owner asked for a finishing operation that goes with the grain where it
can, "the smoothest surface", and cuts the whole surface as 3D Spiral does,
not only one way across it; and that it refuse where the stock does not say
which way its grain runs. What does going with the grain mean for a
spinning bit over a carved surface, which construction gets there, and how
is it judged?

## What "with the grain" means for a bit that turns

From [decision 0061](0061-what-the-stock-is-made-of.md)'s *Grain and
tear-out*: for a turning bit there is no "downhill". What a path controls is
(1) that its passes run along the fibres as they lie on the surface, and (2)
that the edge comes to the surface climbing; what it cannot control is which
way the edge crosses the fibres. Where the surface faces along the grain it
is end grain, and no direction is with it.

So each move is measured by the angle, in the surface, between the way the
tool travels and the fibres as they lie there, `t = g − (g·n)n`, `g` the
grain, level, and `n` the surface's normal where the tool's tip is: **along**
within 20°, **across** past 70°, **diagonal** between, and **end grain**
where the fibres meet the surface at more than 60°. The shares are of the
length cut, of what is not end grain, whole and by the surface's slope:
gentle (under 30°), sloped (30° to 60°) and walls (steeper).

3D Spiral as it stands, on a user's bowl with the grain along its long side:
walls 89% along, but floor and slopes 37% along and 12% across, its round
turns over the floor crossing the grain twice a turn.

## Three constructions tried

**1. 3D Spiral's turns closing in on a slit along the grain.** The floor's
disc cut along a line through its peak, along the grain, and the ring blend
between the slit and the floor's border (an exact cut, the slit's vertices
doubled, and the fraction of a revolution the elliptic angle about its ends).
It lifted a user's bowl's floor and slopes to 55% along, but could not halve
the across share: over half of that ground is the slope outside the rim, a
ring of its own whose turns must go round. A short slit was worse than none
on a long floor (round a point the ring blend is the logarithmic potential:
circles, not 3D Spiral's ovals), and every turn round a slit came to a point
at its ends, the "football shape" the owner turned down when 3D Spiral was
designed. A second blend, the floor's own with the slit held at the least
value leaving nothing beside it higher, was 3D Spiral as the slit shrank, but
left a vertex tied at the slit's value (a false peak, refused on 5 of 12
runs) and crowded the ends more. Dropped.

A blend that counts distance across the fibres as longer (an anisotropic
Laplacian) was ruled out before: on a round or oval floor its solution is
`c(1 − x²/a² − y²/b²)` for any stretch, its level lines the border's own
shape, the turns 3D Spiral already makes (checked numerically on flat discs
and ovals); on a stadium-shaped floor, counting across as longer makes them
rounder, the wrong way.

**2. Lines on the gentle ground, turns on the steep.** The owner's model:
the common way a bowl's inside is cut with a bowl bit, parallel with the
grain back and forth across its bottom, then round along its raised walls,
the pass round overlapping the ends of the passes across. Chosen; built.

## The operation

`strategy = "grain-finish"` (a working name, kept in one place,
`camcraft_core::job::GRAIN_FINISH`), over the area 3D Spiral cuts:

- **The split.** The ground the tool's tip rides gentler than `split`
  (degrees from level, **22.5 to start**, the owner's first guess), found
  on a grid of drops as Parallel finds its steep ground, but its edge a
  level line of the slope: the slope at each node of the grid from the
  heights either side of it, linear across each triangle, and of each
  triangle the part below the split, all made one region. Its edge is as
  smooth as the surface's slope, with no step of the grid in it. On a user's
  bowl, where the lines end on it now lies within 0.013 mm rms of a smooth
  curve through its neighbours (0.027 to 0.039 mm with the trial's edge
  made of the grid's triangles); on the made-up dome 0.004 mm (0.027).
- **Gentle ground narrower than the tool is the turns'.** The gentle
  ground, found a tool's radius past the area, is opened by the tool's
  radius: what the tool cannot pass across with room to spare, between
  steep ground or between it and where the tool falls off the part, is cut
  by the turns going round, along itself. A user's bowl's narrow rim goes
  so; the wider rims of the made-up dishes and tray stay lines, and over
  them lines are 94% to 98% along against 15% to 65% for turns, at no more
  than 8% more length.
- **Knolls are the lines'.** A steep piece with no hole that does not reach
  the area's edge goes round nothing: the lines go over it.
- **The rest of the steep ground must be rings**, each one piece with one
  hole, the gentle ground it goes round. Anything else is refused (below).
- **Lines** along the stock's grain, a stepover times the split's cosine
  apart seen from above, so no more than a stepover apart along ground as
  steep as the split; laid as Parallel's passes; strip by strip
  (`parallel_strips`), a strip being the spans of neighbouring lines each
  overlapping the one before and only it, so a pass goes on to its
  neighbour on the same side and never across what lies between two spans
  of a line; back and forth. One way was tried and left out: 13% to 82% more
  time on the machine and 29 to 163 lifts.
- **Turns**: each ring, the smallest first, a 3D spiral of its own, which
  starts once round its inner border, the split's edge, over the lines'
  ends and the links between them. Nothing reaches past the edge: the tool's
  centre runs to it on the lines and along it on the first turn, which is
  never farther than a stepover from the line beside it, so the stepover
  holds across the seam (largest gap 0.46 to 0.50 of the stepover on every
  shape, measured on the posted programs).

## What it refuses

Each refusal cuts nothing and fails the setup's checks, saying it as one
would to someone at the machine, in two short sentences: what it could not
do and where, then what to try.

- **CC113**: the stock does not say which way its grain runs. "Grain finish
  cuts along the grain, and the stock does not say which way its grain runs.
  Set the grain in the stock's material."
- **CC114**: steep ground that is no ring round gentler ground: a wall along
  one side only, a bank across from edge to edge, or a ring with gentle
  ground on its slope as well as inside it. One spiral goes round one ring,
  and another split may make it one: a user's bowl is refused so at 30°, a
  gentle horseshoe on its outside slope, and cut at 22.5° and 45°. The
  refusal reads "Grain finish cannot cut this with a split of 30.0°: the
  steep ground between X… Y… and X… Y… does not go all the way round one
  patch of gentler ground. Try another split angle, or a boundary that keeps
  to one wall.", the two places the corners of the box round that ground.
  The first wording counted the steep ground's edges and named the smallest;
  a person at the machine has no use for either.
- A ring whose ground the 3D spiral itself cannot cut is refused as the 3D
  spiral's is.

## Measured, at 22.5°

On the posted programs, the machine's time from the run-time model fitted to
the owner's router (700 mm/s², 0.006 mm junction), against 3D Spiral on the
same part; along/across in % of what is not end grain:

| Part | Floor and slopes | Walls along | Whole | Time on the machine | Lifts |
|---|---|---|---|---|---|
| a user's bowl, grain along | 37/12 → 45/11 | 89 → 89 | 62/7 → 66/6 | +0.5% | 2 |
| a user's bowl, grain across | 22/25 → 29/24 | 81 → 81 | 44/16 → 49/15 | +0.9% | 2 |
| the held dish | 24/21 → 67/10 | 63 → 63 | 48/8 → 65/5 | +17.5% | 2 |
| a round dish | 25/20 → 69/8 | 93 → 93 | 49/13 → 76/5 | +11.9% | 2 |
| a long tray, grain along | 63/10 → 85/6 | 98 → 98 | 75/7 → 90/4 | −10.4% | 3 |
| the tray, grain across | 12/60 → 65/24 | 95 → 95 | 26/49 → 71/19 | −7.4% | 2 |
| a dome | 26/19 → 60/10 | 55 → 55 | 29/18 → 60/9 | +8.5% | 2 |
| a bank across a block | refused, CC114 | | | | |

No gouge on any. The material a ball leaves across the seam, two stepovers
either side of it where the surface is gentler than 45°, is no more than 3D
Spiral leaves in the same band (largest 0.030 to 0.038 mm against 0.030 to
0.152 mm; on the held dish 1.16 mm against 1.36 mm, the inside corner of its
floor and its near-upright wall, which a ball reaches neither way).

On a user's bowl the gain is small at 22.5°: little of its floor is that
gentle, and over half its "floor and slopes" is the slope outside its rim,
a ring whose turns go round; with the split at 45° the trial's code took its floor and slopes to 77% along.

## Left for later

- Its name.

## The ring's edge along the split (2026-11-29)

The held dish's inside-wall ring, its area's inner edge the split's, turned
sharply at 108 places, by 169° at the most, and went back round its middle
at 3. Both were spikes in the ring's ground along that edge, where it runs
on the floor beside the foot of the wall: the turn round the inner border
followed each spike out and back. The cause was 3D Spiral's, where an
area's edge runs across the surface, and is fixed there
([0051](0051-one-spiral-that-follows-the-edges.md), "A boundary across the
foot of a wall"). The ring now has no sharp turn and goes back nowhere,
nothing gouges, and the seam's largest gap is as it was, 0.46 of a
stepover. The material a ball leaves in the corner of the floor beside the
near-upright wall, which a ball reaches neither way, is 1.21 mm at the most
where it was 1.16: the spikes reached a little further into that corner,
outside the ring's area. 3D Spiral alone leaves 1.36 mm there.
