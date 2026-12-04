# 0076 — Facing turns along a half circle

**Status:** decided, 2026-12-02: the owner asked for the turn. A facing cut
both ways posts another program; nothing else moves. Amended 2026-12-03
([below](#every-end-done-and-turns-that-keep-to-the-extension-2026-12-03)):
no pass end leaves its strip uncut, turns at an angle keep to the extension,
and CC206 says where. · **Milestone:** 0.15.0

## Question

Facing had no record of its own: its pass extension is in
[decision 0020](0020-defaults.md) and what its passes tell in
[decision 0046](0046-passes-that-know-what-they-are.md). This record holds
how a facing cut both ways gets from one pass to the next.

The owner, 2026-12-02: the linking on the face operation could be better; it
should make a curve, run along the face, then a half circle to the next
pass; as it was, it made two 90° turns. Cut both ways, each pass's tool
centre ran on to the pass extension off the faced area, stepped straight
across to the next pass's line, and cut back: two square corners at each
end, where the machine stops dead twice.

## The rule

Both ways, the tool turns from the end of each pass into the next along one
arc of a half turn (`MoveKind::Arc` about Z, ±π), tangent to both passes,
its diameter the distance between them, bulging away from the stock, at the
cutting feed, role Cut. Where it turns:

- **The reach is kept.** The turn's farthest point is the pass extension off
  the area, so the two passes end half their spacing short of it: on the
  area grown by the extension less half the spacing.
- **Never inside the area.** Where the extension is less than half the
  spacing, the passes end on the area's edge and the turn reaches half the
  spacing off it.
- **Never before the strip is cut.** At an angle, the strip a pass cuts, half
  the spacing either side of its line, runs on past where the line leaves
  the area. A pass ends no nearer than leaves every point of its strip
  within the tool's radius of it: a point `d` across from the line is cut
  while the pass ends no more than `√(r² − d²)` short of it. Along each
  straight piece of the area's edge that need is convex in `d`, so its most
  is at the strip's two sides or at a corner of the area inside it, and
  those are all that is looked at. Along X or Y this never binds: a pass on
  the edge has cut its strip.
- **Level ends.** At an angle two neighbours reach their places at different
  points; the turn starts where the one that reaches farther does, and the
  other is run on along its own line to be level with it, so the arc is a
  true half circle tangent to both.
- **Coming and going unchanged.** The first pass of a level starts, and the
  last ends, the full extension off the area, where the tool comes down and
  leaves; from one level to the next the linker brings the tool as before;
  climb and conventional facing cut every pass the full extension at both
  ends, as before. No setting was added: both ways always turns this way.

The rule is stated once, in `strategy/face.rs`'s module doc, and held by its
tests: a turn is a half circle out to the extension (`a_turn_is_a_half_circle_out_to_the_extension`),
a short extension turns on the edge (`a_short_extension_turns_on_the_edge`),
neighbours at an angle end level and turn off the area
(`angled_passes_run_off_the_area`; at an angle, since 2026-12-03, ended
where each needs and turned within the extension, below), and every point is cut
(`every_point_is_cut_at_any_angle`, below).

## Why the strip, and not the edge alone

The rule first given for this work ended the passes on the area's edge where
the extension is short, on the ground that a pass covers its width as soon
as its centre reaches the edge. That holds along X and Y. At an angle it
does not: the area's edge crosses the strip slantwise, and part of the strip
lies past where the line leaves. Measured by the test that samples a
40 × 25 mm area every half millimetre against every cutting move (arcs
exactly), on a 10 mm tool, at 0°, 20°, 45°, 70°, 90° and 135°, stepovers 6,
9 and 10 mm, extensions 0, 2.5, 5.05 and 10 mm: with the edge alone, at 20°,
stepover 9, extension 2.5, a point was 5.043 mm from any cut, past the
5 mm radius, where the passes cut one way, each the full extension off,
leave none. With the floor above, no case leaves a point farther from a cut
than one way does, and with the extension at least the radius, none is
farther than the radius at any angle.

A cruder floor was tried first and taken out: no pass ending before its
whole strip has left the area. It is simpler but ignores the tool's radius
past the end of the pass, and on the board below at 30° it carried the
turns 6.1 mm off the area against an extension of 3.05.

## What was measured

A made-up board, 100 × 60 mm, its stock 5 mm round it and 2 mm over it, the
faced area 110 × 70 mm; a 6 mm flat, stepover 4.5 mm, pass extension
3.05 mm (half the tool and the tolerance, what a new facing has), one level,
1500 mm/min. Posted by `camcraft job --out` from main and from this change,
read back from the programs (path length, moves, reach of the tool's centre
past the area at the faced level), timed by the simulator fitted to the
owner's router (700 mm/s², 0.006 mm junction), and what the tool met read
from the run's simulated material (decision 0054: the arc of the side's
leading half in material, and the material taken per millimetre of move).

| Passes | Fed path, mm | Moves | Reach past area, mm (X, Y) | Predicted time, s |
|---|---|---|---|---|
| along X, before | 2047.7 | 42 (35 straight) | 3.05, 0 | 104.1 |
| along X, after | 2017.7 | 42 (19 straight, 16 arcs) | 3.05, 0 | 102.0 |
| 30°, before | 2169.0 | 62 (55 straight) | 3.05, 3.05 | 109.8 |
| 30°, after | 2125.4 | 62 (29 straight, 26 arcs) | 4.16, 5.07 | 106.9 |
| 45°, before | 2194.0 | 68 (61 straight) | 3.05, 3.05 | 110.8 |
| 45°, after | 2160.3 | 68 (32 straight, 29 arcs) | 4.60, 4.60 | 108.3 |

All three pass every check before and after: the exact check of every move
against the part, the simulator's verification and the readback of the
posted program.

**What a turn cuts.** A turn starts half the spacing nearer the stock than
the old step did and swings out and back, so where the extension is less
than the radius it takes a corner of the next pass's strip on the way round,
which the next pass then does not.

| Passes | Turns (meeting material) | Most arc engaged, straight / turn | Most mm³ a mm, straight / turn | Taken by turns |
|---|---|---|---|---|
| along X | 16 (16) | 117.7° / 101.4° | 8.55 / 2.18 | 231 of 15 436 mm³ |
| 30° | 26 (13) | 132.8° / 123.5° | 8.63 / 2.64 | 237 mm³ |
| 45° | 29 (15) | 122.3° / 123.5° | 8.48 / 2.73 | 266 mm³ |

The stepover's own engagement is 120° (4.5 of 6 mm). Along X no turn is
engaged more than a straight pass. At 45° the most a turn is engaged is
1.2° past the most of any straight pass. Nothing comes near a slot's
180°, and a turn takes at most a third of the material a millimetre that a
straight pass does. A run test holds it, on a plate faced both ways along X
and at 30° and 45°, as the simulated material reads it
(`run::tests::a_facing_turn_loads_the_tool_no_more_than_a_pass`): no turn
takes more material a millimetre than the most any straight pass does, and
no move is engaged more than 15° past the most of the same facing cut one
way.

**Where a straight pass is engaged more.** At 30° a straight pass meets
132.8°, 14° more than the most before (118.8°). It is each pass that runs
from a turn on the right down into the stock's bottom edge (131.7°, and
132.8° on the one that leaves by the corner). The pass beside it, on the
side already cut, started from its turn at that edge 0.92 mm off the stock
where it used to start 3.05 off, so it swept only its own strip there, not
its whole width, and the material between 2.25 and 3 mm across from it is
left for the next. The next pass takes it as it reaches the edge, with
material from 48° behind square on its cut side where a pass in the open has
it from 30°. A 2D model of the material swept along that pass in 0.05 mm
steps (rim read 0.02 mm inside, which reads every arc about 10° low, the
same before and after) places it where the tool's centre is 5 to 7 mm short
of crossing the edge: the arc there 122.5° against 106.5° to 108° before,
and the material taken 9.33 to 9.61 mm³ a millimetre against 8.72 to 8.98,
some 7% more over about 2 mm. The pass as a whole takes less, 456 mm³
against 473. It is real, small
and at each edge the passes run into at a slant; ending each turn where the
pass beside it has swept its whole width to the edge would remove it, at
the cost of turns standing further off the stock still, and is not done.

## Padding on each side, 2026-12-02

The owner, the same day: the face operation also needs a padding, with the
option of padding on each of the four sides. What is faced was the stock's
footprint grown by the one stock offset, the same all round.

**The rule.** Four lengths on a Face operation, `padding_left` (−X),
`padding_right` (+X), `padding_front` (−Y) and `padding_back` (+Y), the
sides named as the stock's panel names them. Each is added, on its side
only, to what the stock offset grows the footprint by; the stock offset
stays and still means all round (`strategy::face::faced_area`, which the run
faces and the app draws). Nought on every side unless given, and left out
of a job file when nought, so every job already written faces what it faced:
no held program moved, and the record of format 2's defaults is recorded
anew with the four keys (a setting whose default cuts as files did without
it: no new format, `job/migrate.rs`). A padding may be negative, to hold a
side (below); one that leaves nothing across X or Y is refused, naming the
axis, its two sides, their paddings, the stock offset and the stock's size.
Each is a row on the Geometry tab under the stock offset, and can be a
formula as the stock offset can. The pass extension, the turns and the
coverage rule work on the padded area as on any other: the coverage test
runs every angle, stepover and extension on two unequally padded areas too,
one held back on one side.

**Measured, as first built, before held sides.** The same board as above
(stock −5 to 105 in X, −5 to 65 in Y), padded 10 mm on the right and −5 mm at the front, nought elsewhere;
posted with `camcraft job --out`, all checks passing; the tool's centre at
the faced level read back from the programs. Along X it runs from −8.05 to
118.05 and from 0 to 65: the extension, 3.05, past the left side and past
the right padding (115), and the outermost passes at y 0, 5 mm in from the
stock's front, and at its back. At 30° it reaches 4.17 mm past the padded area in X and
5.11 mm in Y, as unpadded passes at 30° do (above).

**First built, a negative padding was not a keep-out.** The passes still
ran the pass extension off the faced area on every side, and at an angle the
turns further: held back 5 mm at the front, at 30° the turns that left by
the front took the tool's centre to y −5.11, past the stock's front edge, so
the cutter swept all of the strip held back.

## Held sides, 2026-12-02

The owner decided it the same day: on a side with negative padding the
cutter never goes past the faced area's edge on that side; what is held back
stays standing, whatever the passes' angle.

**The rule** (`strategy/face.rs`'s module doc, *Held sides*). A side padded
below nought is held, the others free, and on the free sides nothing
changes. The tool's centre keeps a radius in from each held side. The passes
span the area a radius in from each held side, so one running along a held
side is a radius in from it, and each is cut off where it comes a radius
from a held side it crosses. Two neighbours that end on a held side, or
whose half circle or level ends would cross one, are joined straight across
at the cutting feed, role Cut: where both end on the held side that runs
along it, a radius in, cutting its edge; where one ends on a held side and
the other on a free one, at a corner, the straight line between their ends,
which stays where the centre may go because that region is convex. A corner
between two held sides keeps a fillet of the tool's radius. Two held sides
nearer than the tool is wide are refused, saying which to free.

**A cut along each held side the passes cross.** Joined two by two, the
passes meet a held side they cross in pairs, so the straight joins along it
cover only every other gap; between two passes not joined there the cutter
falls short of the edge. With these cuts taken out, the coverage test below
fails in 216 of its 240 cases, a point up to 9.49 mm from any cut against a
5 mm radius (30°, front held, stepover 10). So each level ends with a cut
along each such side, a radius in from it, from end to end, run the
extension past each free side it meets and to the corner's fillet at a held
one, cut one way on the hand climbing or conventional asks, both ways from
the end off the stock. They come last: first, each would be a full-width
slot, 180° engaged, the whole length of the side; last, each takes only what
the passes left at the edge. A side the passes run along needs none: the
outermost pass is that cut.

**Entering.** A level starts where a pass ends on a free side, the tool
coming down off the stock: the start the alternation of levels asks if it is
free, else its other end, else either end of the other outermost pass. Where
no pass ends on a free side, as with left and right held and the passes
along X, or all four held, it starts in material, and the linker's own rule
for a pass starting in material ramps into it along the pass, back and
forth at the ramp angle and the ramp feed; it plunges only where a pass is
shorter than twice the tolerance or would take more than 1000 legs of ramp,
which a facing pass across a stock is not. The cuts along held sides could
start a level off the stock even there, but first they are full-width slots,
as above, so the ramp is taken.

**Held to it.** The coverage test (`a_held_side_is_cut_to_its_edge_and_no_further`)
runs front held, left and right held, left and front held, and all four, at
0°, 30°, 45°, 90° and 120°, stepovers 6, 9 and 10 of a 10 mm tool,
extensions 2.5 and 5.05, both ways and climbing: every point of the area is
within the radius of a cut but those in a held corner's fillet, and no point
of the stock beyond a held edge, three radii out and three radii past each
end, is. Another holds that each level starts off the stock where it can,
and that held sides nearer than the tool are refused.

**Measured.** The same board, a 6 mm flat, stepover 4.5, extension 3.05,
posted with `camcraft job --out`; from the programs, the nearest the
cutter's edge comes to each held edge of the faced area, and whether the
cutter's centre comes within its radius of the stock beyond it:

| Held | Passes | Enters | Nearest to each held edge | Stock beyond |
|---|---|---|---|---|
| front −5 | along X | off the stock past the free left side | 0.0000 mm | untouched, 1100 mm³ |
| front −5 | 30° | off the stock past the free right side | 0.0000 mm | untouched, 1100 mm³ |
| left and right −5 | along X | in material, ramped in along the first pass, Z24 to Z20 over 114 mm at the ramp feed | 0.0000 mm each | untouched, 700 mm³ each |
| all four −5 | along X | in material, ramped in likewise | 0.0000 mm each | untouched, 700 and 1100 mm³ |

The posted program's coordinates are to a thousandth, so the cutter may
stand up to half a micron either side of an edge. All four setups pass every
check. The stock left past a held edge is outside the part, so the check of
stock left over the part says nothing of it; with all four held, the faced
area is the part's own footprint, and the four corner fillets over the part
are a note (CC206, 2,033 columns left more than 1 mm above the part, "where
the cutter could not reach"), which fails nothing.

CC206 has read leftover across beside a steep wall since 2026-12-03
([decision 0045](0045-a-gouge-check-on-the-part-itself.md#leftover-read-across-too-2026-12-03));
its counts here are as measured then, by the rule before.

## Every end done, and turns that keep to the extension, 2026-12-03

The owner now faces boards with this operation and asked for the three
things the first version left unsolved, two of them said in this record
when it was first written and the note of material left with all four
sides held, to be put right, judged by pictures of the path over the stock.

**Material left at the ends of passes.** The rule that no pass ends before
the tool has reached all of the strip it cuts (*Never before the strip is
cut*, above) was applied to the ends where a pass turns into the next, and
nowhere else: a pass's free ends, the first and last of a level both ways
and both ends of every pass cut one way, ran the extension off the area and
no further. Along X or Y that is enough; at an angle, with an extension
shorter than the radius, the far side of the strip runs on past where the
pass ended. Posted on the board below with no extension, 20° cut one way
left 4.4 mm² of the faced area uncut, a point 3.28 mm from any cut against
the 3 mm radius; 45°, 3.4 mm²; 30°, 0.1 mm²; both ways at 20°, 0.25 mm².
Now there is one rule for every end: each pass has where it is done, off
the area and every point of its strip within the tool's radius of it, and
no end of it, free or at a turn, is nearer than that. A free end runs the
extension or to where it is done, whichever is further; on the board that
is 1.43 mm past the extension of nought at 20°, 0.92 at 30°, 0.11 at 45°.
Where the extension is the radius or more, where it is done is never past
it, so nothing changes there.

**Turns at an angle stood further off than the extension.** A half circle
needs its two ends level, and at an angle two neighbours reach their places
at different points along their lines, so the shorter ran on past its own
place and the turn stood off the area by up to half the spacing times the
cosine of the angle between the passes and the side more than asked:
5.07 mm against 3.05 at 30°. The decision's first thought, two quarter
circles joined by a straight square to the passes, does not mend it: a
straight square to the passes with a quarter circle of one radius at each
end needs the ends level too, and at an angle a straight square to the
passes is slanted to the side, so one end of it stands further off than the
other. The turn is now two arcs of one radius, one out of each pass and
turning the same way, and the straight tangent to both: each arc's centre
is kept to the area grown by the reach less the radius, so all of the turn
is within the reach, and the straight runs along the reach, square to the
side the passes leave by. The reach is the extension, or half the spacing
where that is more, as before. Each pass ends where its arc's centre meets
that, and no nearer than its place as before, half the spacing short of
the reach and no nearer than it is done; the radius is the most, up to half
the spacing, that allows that, found by halving to well under a micron. At
half the spacing the two centres are one point, on the line midway between
the passes, and the turn is the half circle of the first rule: along X or
Y nothing moves. A turn that would cross a held side is joined straight
across, each pass run on as far as it may, as before.

The other way to it, each pass ending where its own strip is done and the
ends joined however they lie, is this rule with the turn's ends at the
nearest they may be; ending them where the arcs' centres meet the grown
area instead is what puts the straight along the reach.

**Measured.** The board of the first rule (100 × 60 mm, stock 5 mm round,
faced area 110 × 70), a 6 mm flat, stepover 4.5, 1500 mm/min; every case
posted with `camcraft job --out` from main and from this change, at 0°,
20°, 30°, 45° and 90°, both ways and climbing, extensions 3.05, 1.5 and 0,
and at 3.05 with the right padded 10 mm and the front held 5 mm, the front
held alone, and all four sides held. Read back from the programs: how far
the tool's centre goes past each side of the faced area at the faced level
(left, right, front, back), the length fed, the part of the faced area no
cut comes within the radius of (0.1 mm cells, the fillets of held corners
apart), and the time the simulator fitted to the owner's router gives.
Every case at 0° and 90°, every one with all four sides held and every one
cut one way with an extension of 1.5 or more posts the same program as
before, to the byte but for the header's version; the 18 below changed.

| Case | Reach L/R/F/B, before | after | Fed, mm | Uncut, mm² | Time, s |
|---|---|---|---|---|---|
| 20°, both ways, 3.05 | 3.82/3.82/5.79/5.79 | 3.05 all | 2102.3 → 2059.3 | 0 → 0 | 105.9 → 104.2 |
| 30°, both ways, 3.05 | 4.16/4.16/5.07/5.07 | 3.05 all | 2125.4 → 2071.2 | 0 → 0 | 106.8 → 104.7 |
| 45°, both ways, 3.05 | 4.60 all | 3.05 all | 2160.3 → 2101.8 | 0 → 0 | 108.2 → 105.9 |
| 30°, both ways, 3.05, front held | 4.14/4.14/held/4.93 | 3.05/3.05/held/3.05 | 2003.5 → 1974.9 | 0 → 0 | 103.6 → 102.4 |
| 30°, both ways, 3.05, padded | 4.14/4.14/held/4.94 | 3.05/3.05/held/3.05 | 2163.7 → 2127.8 | 0 → 0 | 110.0 → 108.6 |
| 20°, both ways, 0 | 3.02/3.02/5.79/5.79 | 2.25 all | 2177.1 → 2129.1 | 0.25 → 0 | 111.6 → 109.8 |
| 30°, both ways, 0 | 3.34/3.33/5.07/5.07 | 2.22 all | 2194.4 → 2131.7 | 0 → 0 | 112.2 → 109.8 |
| 45°, both ways, 0 | 3.85 all | 2.19 all | 2202.1 → 2140.1 | 0 → 0 | 112.6 → 110.1 |
| 20°, climb, 0 | 0 all | 0/0/1.43/1.43 | 4174.0 → 4580.0 | 4.42 → 0 | 267.0 → 293.7 |
| 30°, climb, 0 | 0 all | 0/0/0.92/0.92 | 4544.2 → 4922.8 | 0.12 → 0 | 293.3 → 320.2 |
| 45°, climb, 0 | 0 all | 0.11 all | 5029.9 → 5259.0 | 3.42 → 0 | 329.2 → 354.2 |

With no extension, both ways, the turns reach half the spacing off (2.25,
2.22 and 2.19 mm, the spacing at each angle), as along X; the cases at 1.5
are the same within 0.02 mm. Cut one way with no extension, every pass now
runs on past the area where its strip needs it to, and the linker's moves
between them with it: a tenth longer, and nothing left.

**Engagement.** Measured as the first rule was
(`run::tests::a_facing_turn_loads_the_tool_no_more_than_a_pass`, a 60 mm
plate, a 6 mm flat, stepover 4.5, extension 3.05, the most any move's
leading half is engaged and the most material a millimetre each takes, read
from the simulated material), from main and from this change:

| Passes | Most engaged, main | this change | one way | Most mm³ a mm, turns, main / now | straight |
|---|---|---|---|---|---|
| along X | 115.5° | 115.5° | 115.5° | 2.14 / 2.14 | 8.10 |
| 30° | 129.1° (a pass) | 131.5° (a pass) | 116.3° | 2.74 / 6.06 | 8.14 |
| 45° | 125.1° (a pass) | 128.3° (a turn) | 120.3° | 2.77 / 6.29 | 8.39 |

Keeping to the extension costs this. A pass at an angle ends half the
spacing short of the reach, its tool still in the stock, and the turn must
come round within what is left: at 30° on the board 2.1 mm of room, so an
arc of 1.1 mm where the half circle had 2.25. A tighter arc out of a pass,
still in the stock, takes what is left there over a shorter length, and a
tighter arc into one leaves more of the corner behind the pass's start for
the next pass to meet at the side. No curve does better: a pass that must
end where it is done and turn within the extension can turn no wider. The
turns still take less material a millimetre than any straight pass, a
quarter less at 45°; at 45° the most engaged move is now an arc, 2.4° past
the most of any straight pass; and at 30° the pass entered from a turn is
engaged 2.4° more than before. The test holds every move to 16° past the
same facing cut one way, where it held 15°: the 30° pass is 15.2° past.

## Held sides and the note of material left, 2026-12-03

Faced with all four sides held, the fillet each corner keeps over the part
was the note CC206, "2,033 column(s) left more than 1 mm above the part
(tallest 2.00 mm: where the cutter could not reach)". Whether it is right:
CC206 is the setup's, not the facing's. It is what the simulator finds
standing more than 1 mm over the part when the setup's operations are
done, whoever left it and why: it does not know what any operation was
told to leave, and counts stock to leave thicker than that as it counts a
corner no cutter reached. Tabs it never sees, as they stand beside the part
and not over it; the one place material an operation was told to leave is
told apart is adaptive clearing's own note, CC248, which is the
operation's. A held corner's fillet is not what the facing was told to
leave, which is the strip past the held side, but what a round cutter
cannot reach in a square corner, and it stands over the part: the corners
of the faced top are 2 mm proud. So the note is right, and stays; the held
strip, which stands off the part unless the padding holds back more than
the stock round it, is not counted unless it stands over the part, where
it too is material on the part.

What was wrong was that it told a person nothing to act on: a count of
columns of the simulator's grid, and nowhere. It now says how much in all,
in square millimetres of the part, and, for the four largest places, each
one's area, the X and Y it lies between and how tall: the columns of
leftover that touch, side or corner, are one place
(`camcraft_sim::stock::Stock::leftover_places`). The board with all four
sides held: "material left more than 1 mm above the part in 4 place(s),
7.8 mm² in all, up to 2.00 mm (2.0 mm² from X97.442 Y0.026 to X99.986
Y2.694, up to 2.00 mm; …)", one at each corner of the part. No program
changes.

## What is not solved

- **Engagement at an angle.** Turns that keep to the extension are
  tighter, and at 30° and 45° the most engaged move is 2.4° to 3.2° past
  what it was (above). The owner has not cut it.
- **Short extensions both ways reach half the spacing.** Where the
  extension is less than half the spacing, the turns reach half the
  spacing off the area, as along X they did from the first: a turn needs
  that much room.
- The engagement figures are from one plate and one tool.
