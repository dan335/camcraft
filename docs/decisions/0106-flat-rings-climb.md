# 0106 — Every ring of a flat finish takes what it cuts on the side asked

**Status:** decided, 2026-12-15, by the owner's yes to the change; built on
branch `flat-rings`. The held program of `fixtures/jobs/passes.camcraft`'s
flat finish moves; every other held program is as it was.
· **Milestone:** unreleased

## Question

The flat finish ([decision 0010](0010-contour-and-flat.md)) clears each
flat in rings a stepover apart, as pocket clearing does
(`pocket_clearing::Concentric`), and turned every ring so that what is
inside it is on the side asked: climbing, with the spindle turning
clockwise, the inside on the tool's right. Cleared from the edges in, as a
new flat finish is, that is right for every ring but the first. The first
ring runs along the edges, and where an edge is a wall, the wall was on the
conventional side. The cut analysis noted it (CC244): in the held `passes`
job, the flat finish's ring round a small flat beside the pocket's wall and
dome, 73% conventional. Which way should each ring go?

## What was decided

**Each ring takes what it cuts on the side asked**, climbing unless the
operation asks to cut conventional, for the way the tool's spindle turns
(the same setting every other operation reads, `kept_on_right`). What a
ring cuts is the walls beyond it, or the floor still to cut beside it.

- **From the middle out** both lie outside every ring, toward the edges:
  every ring has what lies beyond it on the side asked. This is what the
  flat finish did already.
- **From the edges in**, the rings after the first have the floor still to
  cut inside them: as before. The first, along the edges, is cut in a floor
  still whole on both sides of it, so the floor says nothing; what it takes
  on one side alone is the walls beyond it. Where it runs beside walls it now
  goes with them on the side asked.
- **A ring round an island** is a hole of its region, so what lies beyond it
  is the island: it goes the other way round from the ring along the outer
  walls, each with its wall on the side asked.
- **A ring between two walls**, one ring wide, goes down one wall and back
  up the other, each with its wall on the side asked: both climb.
- **Along an edge of the flat with nothing past it** (a boss's top, an open
  notch's open sides), the ring runs a radius out over the drop and its
  tool only reaches the floor's last sliver, inside it. A ring along such
  edges alone keeps the inside on the side asked, as before.
- **A ring along both walls and open edges** cannot have both on the side
  asked. It goes the way that puts the longer of the two there, walls where
  they are as long, as a scallop's ring that makes its surface on both sides
  goes the way that puts the more of it climbing
  ([decision 0096](0096-scallop-climbs-unless-asked.md)). Where it is left
  with its walls conventional, the analysis reads that true.

Seen from just past each stretch of the ring: a wall where the tool at the
flat's height would touch the part there, an open edge where nothing of the
flat is under the tool a little lower, and else (the boundary, a fixture's
keep-out) nothing said.

Pocket clearing is untouched: its rings along the edges are cut in from the
sweep's edge only where nothing is kept beside the piece, so no wall.

## What it measures

Measured by `crates/camcraft-session/src/flat_rings.rs`, run by hand, before
and after, ring by ring: which side the checks' own measure reads each ring
taking material, in millimetres of the ring, climbing, conventional, and on
both sides (for a flat end mill the reading at the surface and by the chip
are the same); and the report's figures. On the held `passes` job's pocket
setup, run whole, and on `fixtures/step/ops_2d.step` roughed by an adaptive
leaving 0.5 mm, its flats finished by a 6 mm flat at 2.4 mm.

| case | before: climb, conventional, both (mm) | after |
|---|---|---|
| `passes`, the flat beside the wall and the dome (3 rings) | 1.2, 17.1, 23.1 | 20.2, 0.4, 22.0 |
| ops_2d, round pocket 30 across (5 rings) | 128.3, 0, 80.3 | 128.3, 0, 80.2 |
| ops_2d, pocket with an island (8 rings) | 157.8, 12.6, 275.5 | 170.9, 0, 275.8 |
| ops_2d, straight slot 8 wide (1 ring) | 0, 36.9, 27.9 | 35.5, 0, 30.3 |
| ops_2d, angled slot (1 ring) | 0, 36.0, 29.8 | 36.5, 0, 29.3 |

The round pocket's wall ring went anticlockwise, but the reading takes it as
cut on both sides all round: the floor still whole either side outweighs
the 0.5 mm on the wall in its samples. With the spindle turning
counter-clockwise every ring goes the other way round and reads the same, to
a few tenths of a millimetre.

The whole of ops_2d's flat finish, its ramps in included: 20.7 s climbing
and 85.5 s conventional before, 102.4 s and 3.8 s after; CC244 noted 2 of
its 21 passes before and none after. `passes`: 0.2 s and 1.9 s before, 2.7 s
and 0.3 s after; CC244 1 of 3 before, none after.

**What it costs.** Nothing: the same rings, only turned. `passes`'s flat
feeds 1,306 mm and rapids 132 mm either way, 6 lifts, 3 entries, 18 mm of
links and 59.9 s at the feeds asked, 64.5 s on a machine that moves as the
router of `docs/jobs.md` does. Its ramps in fed through air went from 199 mm
to 187 mm. ops_2d's: 9,344 mm fed either way, rapids 1,543 mm and 1,542 mm,
38 lifts, 9 entries, 442 s at the feeds asked and 487.6 s on the machine.
Pictures of each, from above, with arrows along each ring, show the ring
along the walls now going the other way from the rings inside it.

**Rings along open edges.** On the held `four-places` job, the recess
floor's rings run mostly along the floor's open edges and partly beside a
short step. They read 15.1 s climbing and 10.8 s conventional, and stay
so. A first build that turned every ring along the edges with any wall
beside it had CC244 note 4 of their 8 rings, up to 87% conventional: the
samples along the open edges, each taking a sliver, outnumber those along
the step. ops_2d's open notch, two walls and two open sides, read 44.4 mm
climbing and 5.1 mm conventional, and stays so.

## What is left

- Whether a ring along walls and open edges should go with its walls
  however short they are. By what it takes, the walls are most of it: 0.5 mm
  of a wall a few millimetres high against a sliver of the floor along the
  open edges. By the analysis's samples, the open edges. Left for the owner;
  the rule here keeps the analysis and the ring agreeing.
- From the middle out with a stepover more than the tool's radius, the ring
  along an open edge takes a strip inside it as well. It still has what lies
  beyond it on the side asked. Not measured.
