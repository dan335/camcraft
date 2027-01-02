# 0005 — 2D profile and pocket

**Status:** decided, 2026-09-26 · **Milestone:** before the first cut

## Question

The machine is a router that cuts up to a 5 × 12 ft sheet, most of it parts cut
out of sheet goods and pockets cut into them. Z-level roughing and parallel
finishing can clear a pocket, slowly and in 3D, but nothing can cut a part out.
2D Contour and 2D Pocket do both. What should each do, and where does each
decision live?

## What was decided

**The boundary is the operation's own Geometry.** Decision 0002 put picks in
`Geometry`, not the strategy, so "a pocket will clear a picked floor, a trace
will follow picked edges". A 2D operation reads the same `boundary` and picks as
a shape to cut round or clear, not as a limit. Unless the picks are chosen, its
boundary is the part's silhouette (`Geometry::boundary_2d`), so a new profile goes
round the part. `containment` is for a boundary that limits a 3D
strategy; a 2D one's tool goes its radius, plus the stock to leave sideways,
beside the boundary, on the side the strategy says.

*Amended 2026-09-27.* A 2D contour or pocket has no machining boundary: what
is selected is what is cut. So a 2D operation's boundary is
only the silhouette or the picks, and the panel calls it the contour or the
pocket. The additional offset that moved a 2D cut (added 2026-09-26) is
gone: the radial stock to leave, negative included, moves it, and moves the
tool, not the boundary, so floors are still found among the
picks on the boundary. A pocket over the
stock was how we faced; facing is now its own strategy, Face
(`crate::face`).

*Amended again 2026-09-27.* One `boundary` field meaning a fence in 3D and a
shape to cut in 2D needed `boundary_2d` to read one as the other, and left a 3D
containment and offset on every 2D operation. The two are now separate
settings: a 2D operation's `outline` (`Outline`: the silhouette or the
selection) and a 3D one's `boundary` (`MachiningBoundary`), each gated by
`StrategySpec::uses`, with the picks they share in `selection`. The panel's tab
is still called Geometry.

**A profile's side is the strategy's.** There is one `side` for the
operation: outside, inside or on.
Outside, a region's holes are cut from inside them, which is what cutting out a
part with holes means; a part with holes the other way is two operations.

**Floors come from the picks, area by area.** The bottom defaults to the
selection. The boundary falls into areas (an outer ring and its holes),
and each is cut to the lowest picked point in it: picking two pocket floors at
different depths cuts each to its own. A bottom given overrides them all, unless
it is measured from the selection: then each area is still measured from its own
picks, plus the offset, and a top measured from the selection likewise from their
highest. With nothing picked, the part's bottom.

**Levels are even.** Levels spaced by the maximum stepdown leave whatever is
over at the bottom, a sliver. We always space them evenly, so no level is a
sliver and none is deeper than asked.

**The order is the strategy's.** Reordering by nearest neighbour would undo both
orders that matter:

- A profile cuts each ring all the way down before the next, and never a ring
  before the rings inside it: a part's
  holes are cut while it is held, the outline that frees it last, and a part
  nested in another's hole before that hole.
- A pocket is cleared from its middle out, level by level, area by area. The tool
  enters where there is room, every ring after the first cuts one stepover of
  material on its outer side, and the wall is cut last and lightly. Where the tool
  on the innermost ring would leave some of the middle uncut, one more ring is put
  as near the middle as an offset reaches. That is judged by the real tool's
  radius, as are tabs: the stock to leave moves where the centre goes, not how
  wide the tool cuts (corrected 2026-09-26).

Each ring starts where it comes nearest the tool, so a pocket's rings link a
stepover apart and stay down.

**Climb, by the spindle.** With a clockwise spindle a climb cut keeps the material
it leaves on the tool's right. The rings are wound to that, reversed for
`conventional = true` or a tool whose spindle turns backwards.

**Linking is Z-level's.** Stay down up to 5 × the tool, level only, and ramp into
material along the ring about to be cut, wrapping round it as often as the ramp
needs. A ring too short to ramp along is plunged. (A profile's is its own
since [decision 0006](0006-2d-linking-and-arcs.md).)

**Version 7, since removed.** It was version 7, so an older build would refuse it by
name. Job versioning was removed on 2026-09-27: there is one format, and no
backwards compatibility while camcraft is in very early development
(`docs/jobs.md`, Format).

## Rules kept

- **Paths from the model** (decision 0003): every ring is an offset of the boundary,
  which comes from the model's faces and edges, or its shadow.
  Nothing reads the stock grid.
- The part below the boundary is not consulted. A part that reaches past its
  boundary lower down is cut into, and the verifier refuses the program.

## Not taken yet

- An onion skin, to hold parts cut free from a sheet. Tabs are taken
  (2026-09-26): a `Toolpath -> Toolpath` transform any operation can use, in
  `camcraft_core::path::tabs`, on the loops of its deepest cut.
- Finishing passes. A profile's horizontal lead-in and lead-out arcs are taken
  (2026-09-26): in the waste, checked against the areas, shrunk or moved to the
  middle of the longest side to fit.
- A start point chosen by the person.
- Chamfering with a V-bit beside an edge: a V-bit profiles only on the line.
- Rest machining: a pocket cuts its whole area at every level, air included.

## Amended 2027-01-01

**Floors that touch each go to their own.** A pocket's picked floors were
joined seen from above, and the whole cut to the lowest point picked: two
floors of a stepped pocket, or an island's top with the floor round it, were
one area, and the higher was cut down to the lower, which the check of the
part refused (4 mm into the part, on a pocket 8 and 12 mm deep). Such an area
now goes as far as its highest floor, and what lies lower is an area of its
own from there down, cut after it, and so on. Only level faces are floors, and
only where they are all there is of the area on the part: with a sloped face
or a loop of edges among them nothing says how deep the rest goes, and the
area goes to the lowest pick as before. 2D adaptive does the same, and so
keeps apart two pockets at different depths that open to one side and join
outside the part. A profile, which cuts only along the outline, still goes to
the lowest.

Floors that meet only at a corner are pockets apart. The corner they share is
a pick of both, so the higher was cut to the lower; now a pick on a floor that
only touches an area has no say in how deep the area goes. A picked floor the
tool is too wide for, a channel between two floors say, was left with nothing
said: an operation was refused only where the tool fitted into none of them. It
is now counted and said (CC207). The tool fits into a floor where its centre
stands over it at the floor's depth, or where it cuts half of it or more from
beside it.
