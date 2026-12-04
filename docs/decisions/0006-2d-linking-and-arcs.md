# 0006 — 2D linking and arcs

**Status:** decided, 2026-09-27 · **Milestone:** before the first cut

## Question

camcraft's program for a 2D profile round the lego brick was 575 lines, and
1,600 at a stepdown, for a ring of four straight sides and four round corners.
What should such a program be, block by block, and how should it link?

## What ours did

It had short straight moves for every arc and no vertical lead. It ramped round
the ring *backwards* (conventional, against a climb cut) and out through its own
lead-in, because a pass with leads does not close and was walked out and back. It
went up to the clearance height between every depth of the ring, as the next
ramp started 163 mm back along it. Its first move after `M6` went across and down
at once, it never went home, nothing limited how deep a ramp cut per lap, and an
operation-level `stepdown` the format had moved to `passes` was silently ignored.

## Decision

- **Unknown settings are refused** (`deny_unknown_fields` on every table), and one
  of an operation's sections written in the operation is named with its section.
- **The post starts and ends plainly.** A profile gives how its machine goes
  straight up (`safe_retract`, such as `G28 G91 Z0`) and home across
  (`end_home`, such as `G28 Z` then `G28 X Y`) before `M30`. The spindle stops
  and the tool goes up before a tool change, and a rapid from an unknown
  position goes across then down, never both at once: from there a slanted
  rapid could pass through the part or a clamp.
- **An arc is a move.** `MoveKind::Arc` holds an arc or a helix about any axis
  (`camcraft_geom::arc::Arc`). Every consumer follows it: the simulator (as chords
  a tenth of a cell from it), playback, tabs (cut at their edges, lifted as arcs),
  pass reversal, the app, and the post (`G2`/`G3` in `G17`, `G18` or `G19`, in
  pieces of at most half a turn). The engine makes an arc only about X, Y or Z,
  which a three-axis machine can cut; elsewhere it makes chords within the
  tolerance, so the program is always the path that was simulated.
- **Rings are exact.** A ring is lines and arcs (`camcraft_geom::ring::Ring`).
  The outline's points that lie on one of the model's round edges, level as the
  part sits, become that circle's arc, taking its centre and radius from the
  model; the ring the tool's centre follows is that outline moved square to
  every line and arc, a sharp corner opened into an arc about it, and a closed
  one cut where its sides cross. Nothing is fitted to points. The polygon
  clipping still decides the shape, as only it handles a neck that closes or a
  hole that vanishes: a ring is used only where it is the clipping's shape,
  within twice the tolerance both ways, and otherwise the clipping's polygon is.
  The circles are the model's topology's, circles through the tessellation's
  points on a round edge, which lie on the B-rep's curve; reading OpenCascade's
  own circle is left for later, as it would change nothing measurable.
- **Leads are three pieces,** each a tenth of the tool's diameter: a quarter
  turn down in the upright plane, a straight, and a quarter turn level onto the
  ring, tangent to it, so the tool meets the wall along it rather than into it.
  The lead-out is the lead-in mirrored, rising at the end. The strategy makes
  the level arc and the straight; the linker makes the vertical arc, because
  only it knows how the tool arrives.
- **Entry is a choice for a profile:** a helix in the waste beside the lead,
  ending with one level turn that clears its circle to the depth (the default,
  since a router plunging an end mill 38 mm into birch is not what anyone
  wants), a plunge straight down in the waste beside the ring, or a ramp: then
  the ring is one spiral: the lead-in once, down along the ring the way it cuts,
  once round at each depth from where the ramp reached it, straight on down to
  the next, and the lead-out once, from where the last lap ends. That is the
  profile's own path, not the linker's.
- **Leads are on unless turned off** (`leads = false`).
- **Most per lap.** No helix, or ramp round a closed ring, descends more in one
  lap than the stepdown.
- **Three heights.** The tool arrives at the clearance height and leaves at it,
  coming down at rapid to the retract height and then at the plunge feed;
  between cuts it goes across at the safe distance over the material (a minimum
  retraction) or at the retract height (a full one). The traverse used to fly at
  the clearance offset, 10 mm, over the material.
- **Down to the next depth without lifting.** Off the ring along the lead, across
  at that height to where the next depth's way in starts, and down it, when that
  is within the stay-down distance, clear of the part, and cuts little on the way.

## Result

The lego profile with `entry = "plunge"`, one depth and leads posts 39 lines: up
before the tool change, across then down, a plunge beside the ring, a vertical
arc, a straight and a level arc onto it, four straight sides and four `G2`
corners of the model's own radius, the lead off mirrored, and home. With the
default helix and a 6.35 mm stepdown it posts 7 depths in 272 lines, staying
down between all of them, with no gouges and no rapid contacts; it was 1,600.

## From one part to another at the retract height (2026-12-03)

With a minimum retraction a link went across at the safe distance over the
material under it whatever it joined, so on a sheet, or two parts side by
side, the tool crossed from one part to the next 2 mm over the stock, over
ground the operation was not working, where a clamp or a screw may stand
that nothing in the job knows of. On a user's job, two copies of a bowl on
one board roughed and then finished with a 3D spiral, the roughing crossed
from one bowl to the other 24 times 2 mm over the stock, and the spiral's
one link from the first bowl to the second went 2 mm over the roughed top.
The owner chose that a crossing from one part to another go at the retract
height, in every operation, and a crossing within one part stay as it was.

**What a part is.** The setup's part, seen from above, in separate pieces:
the connected pieces of its shadow (`Parts`). Copies on a sheet, two models
side by side, and one model of several solids apart are each separate
parts; one part with pockets, holes, bosses or a floor in several grounds is
one. Every place belongs to the part nearest it seen from above, the first
of two as near, so the ground round a part and half the gap to the next is
that part's. A link is from one part to another where the cut it leaves is
over one part's ground and the cut it goes to over another's: it leaves the
ground being worked and goes to another's. No distance or setting decides
it, and no strategy is asked: what the parts are comes from the part alone,
and which part a cut is over from where it is. So a job with one part is
linked exactly as it was.

Weighed and not taken: separate areas of one part, a strategy's separate
pockets or grounds (they need each strategy to say which of its passes
belong together, and the crossing between them is over the part itself,
whose material the linker knows, where no clamp stands; the owner asked that
moves within one part stay low); and the connected pieces of what the
operation cuts (on the user's job the roughing cuts the gap between the
bowls, so it is one piece and its crossings between them would stay low).

**The rule.** With a minimum retraction, a link from one part to another is
never made staying down, nor across at the height it came off its cut, but
lifted, and across at the retract height or higher where the material is,
as a full retraction crosses; then down to the safe distance over the next
and in, as any lifted link. A link within one part is as it was. A full
retraction is as it was.

**Measured.** By the build before and after, the same checks passing and
nothing gouged:

| job | crossings between parts, before | after | within one part | predicted time |
|---|---|---|---|---|
| a user's two bowls: roughing | 24, 2 mm over the stock | 22 at the retract height, 5.1 mm over the stock; 2 short hops in the gap, each end nearest one bowl, as before | 36, unchanged | 72.40 min, 1.7 s more, with the spiral |
| a user's two bowls: 3D spiral | 1, 0.5 mm over the stock's top, 2 mm over the roughed top | 1, at the retract height, 6.6 mm over the roughed top | | |
| two made-up dishes on a sheet: roughing | 5, 2 mm over the stock | 5, at the retract height, 5 mm over it | 28, unchanged | |
| two made-up dishes on a sheet: 3D spiral | 1, 2 mm over the stock | 1, at the retract height | | |
| `examples/sheet.camcraft`, five programs | 11 links between its five parts, 2 mm over the sheet | each at the retract height, 5 mm over it | unchanged | 1,640.1 s, 1.7 s more in all |

The predicted times are a model of the user's router, fitted to its real
runs. Every other held job (`fixtures/jobs/*.camcraft`, `examples/rail-jig.camcraft`)
is of one part and posts the same programs, byte for byte; of the held
programs, only the sheet's five move, recorded anew on Windows and Linux.

Not done: a full retraction may still stay down from one part to another
where the stay-down distance reaches; and a crossing whose two ends are
over one part's ground but which passes over another's on the way (a part
wrapped round another) is a crossing within one part.
