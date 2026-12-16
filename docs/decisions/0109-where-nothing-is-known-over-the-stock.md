# 0109 — Where nothing is known, over the stock as it stands

**Status:** accepted, 2026-12-15, from the coordinator's brief for branch
`arrive-and-neck`, after a bug hunt of release 0.24.0. Safety fixes: a
posted program rapided 10 mm deep through uncut stock and every check
passed; a drilling fed its first peck 9 mm deep in one go. Amends what
[0080](0080-fixtures.md) said of where a program comes and goes, and what
[0083](0083-metals.md) stage 7 said of where a hole's pecks are counted
from. The third fix of the branch, chords at a slot as wide as the tool,
is in *Also* below.

## Question

An operation's clearance height is the height its program comes to its
first cut at and leaves its last at. A job can measure it from the model's
top, and stock can stand higher than that: thicker stock over the model,
or stock an earlier roughing kept to the model's outline left standing
round it. Where does the tool go across then? And a drilling starts each
hole from its rim: where stock stands over the rim, where does it start?

## What was wrong

- **The arrival height knew the fixtures, not the stock.** `traverses()`
  (`run/operation.rs`) raised the clearance height over every fixture's top
  and its clearance ([0080](0080-fixtures.md)), since where the tool comes
  from before the first move and goes after the last is not known. It did
  not raise it over the stock. Links inside an operation were safe: they
  fly over the stock as it stood, by the safe distance. The first and last
  moves were not. A program posted for a control that pauses for a tool
  change went `G0 Z25` and then across through stock standing to Z35.
- **No check looked.** CC106 reads the simulator, which cuts the path
  from its first move on and so never sees the move to it. CC117 holds the
  first and last moves over the fixtures; nothing held them over the
  stock.
- **A drilling measured from the rim alone.** Its R plane was 2 mm over the
  rim and its pecks were counted from the rim, though stock nothing had
  faced stood over it: under 6 mm of stock, the first peck went 9 mm in one
  feed and every peck backed out to 4 mm inside the stock.

## Decision

- **An operation comes and goes over the stock as it stands.** Its
  arrival height is the highest of its clearance height, the highest the
  stock stands anywhere as the operation starts with the safe distance
  over it, and every fixture's top and its clearance. The stock is the
  simulator's, as the operation starts: what every operation before it in
  the setup, and the setups it starts from, left. A clearance height the
  job gives under it is raised, as one under a fixture is, and the result's
  `clearance_z` says where it went. Leaving at that height, the tool is
  over the stock the next operation starts from too, which is no higher.
- **CC106 holds it.** It fails a program whose first move or last is lower
  than the highest the stock stood before it, less the tolerance, and says
  where and how deep; passing, it says the height the program comes and goes
  at and the stock's top. It reads the program's moves and the simulator's
  stock, not how the height was chosen: what made the moves is checked, as
  CC117 checks them against the fixtures. A new code was not needed: a
  crossing through the stock at the start is a rapid through the stock.
- **A hole is drilled from the stock's top over it, where that is above
  its rim.** At the cut, when the stock as it stands is known, each hole's
  start (`Hole::start`) is the highest the stock stands within the drill's
  radius of its axis, where that is more than the tolerance over its rim;
  the rim otherwise. Its R plane is 2 mm over its start and its pecks are
  counted down from there. The rim stays the hole's top: a spot is still as
  wide as asked at the part's face. A posted canned cycle is read from the
  path as before, and now matches it under stock too.

## Also: a slot as wide as the tool, and what CC112 says

A contour's ring is pulled onto the part point by point, and between two
points the chord's middle is pulled too where the chord strays more than a
quarter of the tolerance. Pulling looked out from a point in the part as
far as the reach and bisected back; where the reach landed in the part
again, as across a slot or notch as wide as the tool, where the rings round
its two mouth corners meet in a cusp, the point was not pulled and the
chord was kept: 0.0016 mm past the tolerance into the corner. Now, where
the reach is in the part again, it steps out a quarter of the tolerance at
a time for the nearest way out (`Puller::nearest_out`, `waterline.rs`).
Beside a convex corner the way out of a chord's middle is about twice its
sag, so any chord sagging more than the quarter finds it.

CC112's figure was how much higher the tool would have to be to clear the
part, which beside a wall is the wall's height: 0.0016 mm into the wall read
"deepest 7.950 mm". It now says first how far the tool is into the part the
shortest way out, sideways or down, the least it would have to be shrunk by
all round, found by halving at the deepest point of each move that goes in
(`gouge::all_round`); then how much too low it is.

## Programs

No held program moved: none of the held jobs has a clearance height under
the stock's top and the safe distance, stock over a hole's rim, or a slot
as wide as the tool. A new held job, `fixtures/jobs/notch-and-holes.camcraft`,
has all three. Posted by 0.24.0 its walls came down to Z14 after their tool
change, under the stock's top at Z16, its notch's contour failed CC112, and
its holes' first pecks went 7 mm through the stock from an R plane inside
it; posted now, the walls come down to Z18, every check passes, and each
hole is drilled from Z24, the stock's top, its R plane at Z26.

## Not done

- Bore, circular and thread milling start from the round wall's own top
  too. Under stock over the rim the linker's entry takes the tool down to
  it, and stock above the rim inside the circle is left; not changed here.
- The post still goes down first then across from nowhere known
  (`render.rs`); with the arrival height over the stock that is safe, and
  the post is unchanged.
