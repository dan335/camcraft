# 0107 — A finish cut both ways climbs against the grain

**Status:** decided, 2026-12-15, from the owner's rule that day; built on
branch `grain-both`, stage 3 of [decision 0097](0097-cut-by-the-grain.md).
No program moves with *Use grain direction* off, or for a finish set to cut
one way. · **Milestone:** unreleased

## Question

Where the stock's grain rises into the surface ahead of the edge, a cut
that goes conventional lifts the fibres and can tear them; one that climbs
presses them in. A finish that cuts one way chooses for the whole of it. A
finish that cuts both ways (lines back and forth, rings either way) cuts
half or so of its length against the grain conventional, wherever its
passes happen to run. With *Use grain direction* on, should such a finish
choose which way each stretch is cut, and at what cost?

## The owner's rule

On 2026-12-15 the owner said: extra time is fine if the finished product
comes out perfect; it is not always about shorter cuts; with *Use grain
direction* on he wants the best result possible as long as it does not take
forever. So, for every finish that can cut both ways:

- A closed ring is cut the way that puts more of its against-grain length
  climbing; what is still conventional against the grain is cut backwards.
- An open pass is cut so that none of its against-grain length is
  conventional: each stretch is cut backwards, or the whole pass is turned,
  whichever leaves the better path, fewer lifts and less air for the same
  result. The cost is reported; it is a question only if it is of another
  order, a program twice as long.
- Only with the switch on, and only for operations set to cut both ways.
- Links stay sensible: no hop over uncut stock, no new plunge into the
  stock, no dwell on the finished surface; a stretch cut backwards is
  reached by the same kind of link the operation already uses.

## Decision

After the passes are ordered and before their feeds are eased, the
operation's passes are cut once in a copy of the stock, as easing already
does, and read against the grain both ways at once: the same samples, the
same surfaces met, the travel taken as laid and backwards
(`GrainReading::both_ways`). Reversing the travel turns a conventional
sample against the grain into a climbing one and nothing else, since the
band is the surface's and the spindle's to say.

Each sample then asks to be cut as laid (backwards it would be conventional
against the grain), backwards (as laid it is), or either.
`path::grain::ways` turns the passes:

- **A closed ring** is turned round, from where it starts, where more of it
  is conventional against the grain as laid than would be backwards, so
  nothing else about it moves. Scallop and waterline go down from ring to
  ring by a ramp inside one pass; there each ring after a ramp is turned in
  place, and the ramp is as it was.
- **An open pass**: each run of samples asking to be cut backwards is a
  stretch cut on its own. The pass is cut up to it; the tool goes over the
  stock to the stretch's far end and comes down as the operation comes down
  onto any pass; it cuts back over the stretch; it goes back over it and
  down, and the pass goes on. Ground either way between two stretches is cut
  backwards with them. Between a stretch and ground cut as laid, the
  stretch reaches a tool's radius into the ground either way would do, so
  the lead off the pass before it and the lead onto it fall there. Ground
  at either end of a pass may be cut with the stretch next to it, which
  then needs one hop, not two. The whole pass turned is tried the same way.
  Of all these, the one that lifts fewest times is kept, then the one that
  goes least far between cuts.
- **Links.** The way onto each stretch, and back from it, is told to hop
  (`Facts::hop_onto`): the linker never stays down along the surface onto
  it, and goes across above and down only where that cuts nothing. Along
  the surface, the way there would cut the stock still to finish the way it
  was turned from, and the way back would ride the surface just finished
  the wrong way. A first try let the way back stay down over the finished
  stretch: on the dish's lines it then grazed the steep wall it had just
  cut, 53 mm read conventional, a third of what the lines cut so before.
- **What is never turned:** a move that is not a cut (a strategy's own ramp
  onto a ring); a pass laid neither round at one level nor over the part,
  as a ramp finish's down a wall, which cut backwards would go up under
  stock not yet reached; a pass told it starts clear of the part; a sample
  conventional both ways, where the tool cuts a wall on each side. These
  are counted as left.

The strategies that cut both ways are covered: scallop, contour, ramp,
pencil, spiral, morphed spiral and radial set to both ways; parallel, which
always does; project and morph set to both ways. The flat finish, the 3D
spiral and the grain finish are not turned: the flat finish's ring
direction is another piece of work, the 3D spiral's direction on bosses is
an open question, and the grain finish lays its lines along the grain
already.

The JSON report gives what was done under `load.grain.ways`, the run's
line and the Analyze tab's grain row say it, and `camcraft picture
--color-by grain` gives a line for it in its legend. CC240, walls cut
conventional against the grain, stays silent where the rule turned them; on
an operation turned that still has a stretch so, its detail says how much
turning left and that it is conventional either way, or a ramp, a lead or a
pass down a wall, which are never turned.

## Result

Measured by hand (`grain_ways::measure`, in `scripts/by-hand.txt`) on six
trial jobs, made-up parts: a bowl, an oval and the dish, each with its
grain along X and at 30°, roughed and finished with a 6 mm ball (the dish a
4 mm ball) at 2000 mm/min and 0.8 mm stepover, the feed against the
grain left at the cutting feed so only turning moves the time. Time is the
router's of `docs/jobs.md` (700 mm/s², 15240 mm/min level, 7620 upright,
0.006 mm junction deviation). Conventional against the grain is read on the
program as linked, as the report reads it.

| finish | conventional off, mm | on, mm | time added | lifts off → on |
|---|---|---|---|---|
| scallop | 238 to 2190 | 0 to 3.9 | under 0.1% | unchanged |
| parallel | 149 to 973 | 2.5 to 10.1 | 6.8% to 43% | 1–6 → 70–118 |
| radial | 30 to 433 | 0.3 to 17.0 | 1.3% to 14.7% | 1–3 → 12–348 |
| spiral | 314 to 914 | 0 to 9.6 | 0.3% to 20.4% | 2–7 → 10–134 |
| morphed spiral | 502 to 2461 | 0 to 13.5 | 5.5% to 14.7% | 2–6 → 22–142 |
| pencil (the dish) | 16 to 19 | 0 | none | unchanged |

- Scallop turns its rings and needs nothing else: 13 to 38 rings, no stretch
  and no lift added.
- Of what is left, cutting moves hold only what turning says it left, 11.9
  mm on the oval at 30° cut by radial spokes, conventional both ways; the
  rest is on the linker's leads and links, the most on the dish's lines,
  8.6 mm of 149. Nothing comes down into the stock that did not before (no
  entry into material by a ramp or helix, before or after).
- The cost is the lifts. The most, 43%, is the dish's lines at 30°, a small
  part of short lines with 34 stretches; on the bowl and oval, lines take
  7% to 14% longer. No finish came near twice as long.
- The cut analysis counts more lifts it thinks could have stayed down
  (CC243): on the bowl's lines at 30°, 1 before and 57 after. Each is a hop
  onto or back from a stretch, where the linker found no level way across
  that cuts nothing and lifted to its retract height.
- Contour and ramp set to both ways cut nothing conventional against the
  grain in these trials, so turning had nothing to do; their time moved by
  up to 1.4% from the walls ordering of stage 4, which the same switch does.

Pictures (`camcraft picture --color-by grain`, before and after, on the
bowl): the scallop's wide vermilion, conventional, on its two against
quarters is narrow after, climbing, with nothing else changed; the lines'
wide stretches on the same quarters are narrow after, and the hops onto
and back from each stretch show as short lifts over those quarters only.

## What is not done

- **The leads and links.** What the linker adds is not turned; a few
  millimetres a finish are left on them.
- **CC243** notes the hops as lifts that could have stayed down where a
  level way across would cut nothing but the linker found none.
- **Flat finish, 3D spiral, grain finish**: not turned (above).
