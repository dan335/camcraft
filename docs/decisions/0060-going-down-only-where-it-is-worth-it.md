# 0060 — Adaptive clearing goes down only where it is worth going down

**Status:** decided, 2026-11-26 · **Milestone:** 0.14.0

## Question

A user's bowl, roughed by adaptive clearing with slot clearing, went down a
helix ten times in a row at one level, eight turns down each, then a pass
mostly through air. Read back from the posted program and cut in a height
map, no helix's bore held 2% of what a full one at that depth would; between
them, passes a few steps long went round on the spot. On another machine the
same job went down about twice as many times. What made it go down there?

## What was found

The level's clearing was instrumented on the user's job: what was left when
no pass could start, what each way of going in refused and why, and what
each helix's bore held.

- **A flat face had two levels, less than a micrometre apart.** The model
  says the face's height exactly; its triangles lie a fraction of a
  micrometre above it. Flat area detection makes a level on the face, at the
  height the model says, and finds the face's top again as a peak, from the
  triangles' corners. Flats are one level where they are within a tenth of
  the tolerance of one another, and so are peaks, but each list only within
  itself: put together, the two stayed two levels. The 3D test part
  (`fixtures/jobs/ops-3d.camcraft`) has the same: a flat and a peak 0.01 µm
  apart, two levels.
- **The lower kept off the face.** At it, the face's triangles stand that
  hair above what the stock to leave allows, so the tool could not stand
  over the face: the level cleared up to both sides of a band over it and
  left the stock over the band's middle, where the band is a little wider
  than the tool reaches from both sides: a strip under 5% of the tool's
  width.
- **The higher had only that strip to cut.** Material narrower than the
  load is taken along it from outside in
  ([decision 0036](0036-adaptive-levels-order-and-entries.md)), but here
  none was: the level counts what is left worth a pass by shrinking it by
  half the tolerance and the arc tolerance, and the way along shrank what
  was already shrunk by as much again. A strip between two and four times
  that wide was worth a pass to the level and nothing to the way along it.
  Each pass along the strip went round on the spot, it being far narrower
  than the load; the way along took nothing; after two the start was not
  tried again.
- **Then it went down into it.** With no start left the level went in as
  into a closed area: the way along took nothing, the slot down the middle
  was refused, the area being partly cleared, and a helix went down at the
  deepest point of the strip. The bore took a stretch of the strip off, the
  next start went round on the spot again, and so on, ten times. Nothing
  asked whether what was there was worth going down into. Nor was the strip
  a crumb, which was judged by the box round a piece: a strip far thinner
  than the tolerance but long is not small across.
- **The ten helixes were all of the job's.** Its other fifteen entries are
  slots down closed areas' middles.
- **Between machines.** Where the face's triangles stand above the plane,
  where the band the lower level kept off ends, how wide the strip is, and
  where the passes along it go round on the spot, all turn on differences
  of a fraction of a micrometre: the count of helixes follows them, so it
  is no surprise that another machine's rounding gave twice as many. Not
  checked on that machine.
- **The passes before were not at fault.** The strip is not what a slot or
  a pass left beside itself: the regions of what the tool has swept err
  outward, so the books never keep material the tool took. It is the stock
  over a face that a level a hair too low could not go over.

## Decision

- **Flats and peaks within a tenth of the tolerance of one another are one
  level, the highest**, as flats among themselves and peaks among themselves
  were: the strategy makes them one, whoever found them (`adaptive_rough`).
  The highest is where the triangles are, so the tool stands over the face
  there and nothing is cut into.
- **What is worth a pass is judged once.** The way along material narrower
  than the tool asks of the material as it stands, shrunk once, as the level
  does, whether any of it is left worth a pass; and the way is come to from
  where the tool is, where it was come to from a point inside the material
  it was going along, which a stay-down link could not be found from.
- **Nothing narrower than the tool is gone down into.** A closed area not
  yet gone into holds a disc the tool's size, less what the level shrinks
  what is left by: its material reaches the tool's radius past every place
  the tool may be in it. A piece that does not is what passes left beside
  where they went, or what only the edge of the tool's reach crosses; the
  tool can come at it from where it may be. It is taken along from the
  side, nearest first, before going down into an area further away; where
  no way along takes anything of it, it is left, and counted left. A helix,
  a ramp or a slot goes down only into a piece as wide as the tool. Not to
  machine cavities, only such a piece is a cavity left.
- **A crumb is judged by its width, and is what is not worth a pass.** It
  was a piece smaller across its box than a quarter of the tool's radius
  ([decision 0007](0007-adaptive-clearing.md) said a quarter of the tool).
  By width, neither quarter would do: either leaves whole a free-standing
  ridge narrower than it, and decision 0036 takes a ridge 0.4 mm wide along
  with a 6 mm tool, which its test holds. By the box, a strip far thinner
  than the tolerance was not a crumb. What a level leaves anyway is what is
  narrower than its tolerance, twice what it shrinks what is left by
  (`LevelParams::sliver`), so that a wall is never left more than the
  tolerance past its stock to leave: that is now the only measure, and the
  quarter is gone. A piece narrower than that is not worth a pass and is
  left; one wider but narrower than the tool is taken along, or left where
  no way along takes it; one as wide as the tool is cleared, gone down into
  where there is no way in from the side. No new setting, and no number of
  its own.

## Measured

Tests on shapes made in code (`strategy/adaptive/tests.rs`), each failing
without the change:

- a ring of material standing free, 0.06 mm wide with a 0.01 mm tolerance:
  worth a pass shrunk once and nothing shrunk twice. With slot clearing and
  without, it is taken along from the side, staying down, nothing is left,
  and no helix or ramp goes down where its bore holds less than half of what
  a full one would. Before, it went down helixes into it;
- a closed band round an island, 6.4 mm wide for a 6 mm tool, slotted round
  its middle: the strips the slot leaves either side are taken staying down
  from it, where the first was lifted to (see Consequences for how many
  passes the inner one takes);
- a flat band round a pocket, a little wider than the tool, its face said
  half a micrometre below its triangles: with slot clearing and without,
  one level at the band, where there were two, and nothing goes down at it.

On the user's bowl, as it runs on this machine, and its program read back
and cut in a height map of 0.2 mm cells by a simulator written apart from
camcraft:

| | before | after |
|---|---:|---:|
| helixes | 10 | 0 |
| slots along an area's middle | 15 | 15 |
| passes | 127 | 79 |
| links that stayed down | 99 | 63 |
| rapids | 72 | 46 |
| fed, change | | −4% |
| rapid, change | | −20% |
| stock left, every cell | | the same |
| left by the run, more than 1 mm above the part (CC206) | 4 columns | the same 4 |

CC206 has read leftover across beside a steep wall since 2026-12-03
([decision 0045](0045-a-gouge-check-on-the-part-itself.md#leftover-read-across-too-2026-12-03));
its counts here are as measured then, by the rule before.

The material taken off is the same to a thousandth; every cell of the
simulated stock after the roughing is the same height, as what the helixes
went down into was narrower than a cell.

Of the jobs held to recorded programs (`fixtures/jobs/`, `examples/`), only
the 3D test part's roughing moved: its flat and peak 0.01 µm apart are one
level, 2 passes fewer, its two helixes as they were. The dish's two helixes
and the slotted job's four slots are where they were; no other held program
changed, on Windows or on Linux.

## Consequences

- Where a level now leaves a strip narrower than the tool that no way along
  takes, it is counted left and said, where it was gone down into.
- A flat area at a face the model says exactly is cut at its triangles'
  height when they are a hair above it: within a tenth of the tolerance.
- Not settled here: on the band barely wider than the tool, the strip the
  slot leaves on its inner side is taken in about fifty passes a couple of
  millimetres long, all staying down, where before it was one way along
  106 mm and nine such. After the way along the outer strip, the tool can
  stand beside the inner one, so passes start there and are steered; each
  runs along the very edge of where the tool may be, takes its couple of
  millimetres and ends in air. A way along it is cut to pieces the same way
  where it lies on that edge, its chords crossing it. Kept off the edge
  (clipped to where the tool may be a little inside it) and taking every
  narrow piece in turn were tried and taken out: neither helped here.
