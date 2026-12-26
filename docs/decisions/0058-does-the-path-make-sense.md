# 0058. Does the path make sense

Date: 2026-11-26

## Context

Decisions 0054, 0056 and 0057 read what each tool meets as it cuts and show
it. The owner asked that a job also be checked for sense, not only safety:
a helix down into a hole already bored, a ramp fed slowly through air, a
lift over material that is no longer there, a pass the wrong way round, a
finish doing a roughing's work. Each is a figure in the Analyze tab, and
past a limit, a note in the checks.

Rules set with the owner: a note never fails a job, never stops a program
being posted, and never moves one; every limit says its reason and comes
from the job's own settings or the thing's own definition, never a tuned
number, and a measure with neither stays a figure; the measures ride on the
reading, so they are on in the app always and on the command line with
`--chips`, and cost generating nothing to speak of.

## Decision

The measures are worked out from an operation's path, what its tool met
(`load::Engagement`) and how long each move takes, in one pass
(`load::sense::Sense`). The checks note them (`camcraft_session::sense`,
CC241 to CC246) at the checks' least severity that never fails a job, a
note; each note names its worst move, which the app's flags go to. The tab
shows them under the figures, *Does the path make sense*, added up over the
operations read.

1. **Entries** (CC241). Each run of ramp moves, down a helix where any goes
   round an arc, that meets material: what the simulator took on it,
   against the tool's own body from its tip to the depth from the highest
   material under the entry to its foot. The body is integrated from the
   tool's own underside, kept with the reading in rings of equal area
   (`Engagement::own_volume`). Noted when an entry took less: it went down
   where the material was already cut away. Straight plunges are left out,
   as a plunge always takes its own shape.
2. **In air**: time and distance fed through air by kind of move, cut,
   lead, link, ramp, helix, plunge and retract, each move counted by the
   share of its samples in material. A figure: nothing in the job says how
   much air is too much.
3. **Above the material** (CC242). How far each entry is fed down before it
   meets material, to the sample before the first in material, so it is a
   least to within a sample's step; and how long. The job says where an
   entry should start feeding: `linking.safe_distance`, how far above the
   material the tool stops rapiding and feeds. Noted past it by more than
   the reading can tell, a micron, and than the program can state, a step
   of its last place (0.001 mm in a millimetre program): the entry's start
   and the floor it meets are each posted to that, and a height over by
   less is one the program cannot be told to start lower. (Held to the
   micron alone, an entry read a micron and a quarter over was noted, with
   *the highest 2.00 mm*.) The height noted is printed to as many places as
   tell it from the limit.
4. **Lifts** (CC243). A lift starts where a retract or a rapid follows a
   move at a feed, and comes down where the tool comes back to the
   material: at the start of the first move after it that is not a plunge
   or a ramp, or partway down the first plunge or ramp that meets material,
   at the sample before its first in material, read as the reading reads a
   move (its side's cells each taken as cut). A plunge or ramp through air
   is part of the lift; one that meets material is cutting from there,
   whatever its role, by the reading's own account of what it meets. What a
   lift takes is its moves up, across and down to there: what staying down
   could have saved at most, with no move that cuts in it. (It first came
   down at the end of every plunge and ramp after it, so a lift onto a slot
   cut by ramping along its middle took the slot's ramping, minutes of it,
   and was asked straight across to the far end of the ramp, where the tool
   never went straight to: on the example with a machine, 82 of 320 of the
   roughing's lifts could have stayed down, taking 10:38; asked to where
   each comes back to the material, 107, taking 8:24. Of the lifts onto a
   plunge or ramp, 30 more could have stayed down, the line now at the
   height the tool comes back to the material rather than at the foot of
   its descent, which cut what stood between, and 1 fewer, its rise over
   that higher line within the safe distance; the lifts themselves are the
   same 320.) Asked once for each lift, where it comes down, before that
   cuts anything, the moves down before it having cut nothing: would going
   straight across, level at the higher of where it left and where it comes
   back to the material, lower anything in the stock as it stands (`Stock::lowers_any`, each cell within reach asked as the
   sweep asks one); and how far above that line it went. It could have
   stayed down where the line would have cut nothing and it went further
   above it than `linking.safe_distance`, the most the job asks it to clear
   material by: one that rose no more than that, as out of one of the
   sheet's holes and across to the top of the next, where each hole's helix
   starts, went no higher than it had to; all eleven of those read as
   could-stay-down before this. A line below the stock's floor runs through what holds
   the stock, a bed or a board the stock does not hold, and is not counted
   as one that could stay down: the sheet's through-holes, cut a little
   past the stock, read so. Noted for each operation with any. Where it comes down is
   always known when it comes down, so every lift is asked; one the path
   ends in, never coming back, is no lift.
5. **Which side** (CC244). A sample cuts on the right where most of what
   it takes lies right of the way it goes, on the left the other way, and
   on both where it lies about the axis, as in a slot or straight ahead
   (`Met::sides`). Where the tool's end cuts, a ball's, a bullnose's or a
   V-bit's, that is where its end's cutting cells lie across the way,
   each weighted by the swept area it stands for (`Sample::cuts_on`):
   on a wall the wall's side, where the end touches it, whatever the
   flutes above take of the stock on the other side. Where only the side
   cuts, as a flat cutter's going along, it is the side's arc, the right
   where the side meets material at the right flank and not the left.
   (Until 2026-12-10 the side's arc alone was read, so a ball finishing a
   wall read the stock above its equator, on the side still to finish,
   and not the wall its end was cutting: a ball along a 60° wall cuts 0.75
   of its radius to the wall's side, `a_ball_cuts_on_the_side_its_end_cuts`,
   and read no side.) Every program here turns the spindle clockwise
   (`M3`), and with it the right is climb: a tooth comes round from the
   front to the right, meets the material where its chip, `fz · cos θ`
   across its radius, is thickest and leaves it at the wall, where it is
   nothing (`the_side_the_material_is_on_is_read` holds that a strip on the
   right is read as climbing, and one on the left as against it). Noted where
   an operation is asked to cut one way and a pass, a run of cuts, spends
   more than half its cutting on the other side: more than half is the
   definition of mostly. What it cuts on both sides or ahead counts as not
   against, so that most of a pass is most of what it cuts (from
   2026-12-11; it was most of its one-sided cutting, so a ring cutting on
   both sides all but 1% of its way was noted for that 1%).

   That is how an operation that clears material is read, where the chip
   is the point. An operation that finishes, every one that does not clear
   (`Uses::clears`), is asked to climb or cut conventional at the surface
   it makes, and so is read there (from 2026-12-11, decision 0096): at each
   sample the run read, the surfaces the material it leaves has there,
   each wall at its side, else the ground where the tool touches it, and
   how the edge meets each as the tool goes, the grain's own reading of it
   (`Travel::at` and `SurfaceTravel` in `load/grain.rs`, decision 0097),
   which needs no grain. Climbing at the surface is the right as above.
   Two walls met each its own way, as in a slot, are both; so is ground
   whose strip between the cusps lies across the tool's axis, the cells it
   touches more than half a cell to each side of it across its way: nearly
   level, made one way on one side and the other on the other, whatever way
   the plane through it leans by a cusp. (Read without that, the held
   dish's level floor read 11 rings of a scallop as conventional by the
   lean of that plane.) Reading a finish by its chip noted rings that make
   all their surface climbing: on gentle slopes a roughing left terraced,
   the chip is taken from the terraces on the side still to finish, 29 of
   a bowl's 130 rings. The report says which reading its figures are
   (`sides_read`).

   It is read at the surface only where the tool's shaped end decided the
   sample's side (`CutOn::by_end`): a ball's, a bullnose's, a V-bit's or a
   taper's profile cutting going along, where what the end takes lies off
   from the surface it leaves. Where only the upright side cuts, as a flat
   cutter's going along, the side that cuts is the side that makes the
   wall, so its arc is already the surface's reading, and it is kept; and
   what a flat end makes is level floor, which has no side. Read at the
   surface there, a floor pass beside a recess's wall it did not make
   fitted its plane through the wall's foot and called a side, and a cut
   out in a slot as wide as its cutter read the waste's wall as much as
   the part's: the held four-places job's floor, all 4 of its passes noted
   at 100%, and the sheet's cut out, 11 of 23, neither true (2026-12-11).
   A slot cuts on both sides, the part's wall and the waste's alike, and
   is read so: which of its walls is the part's the stock does not say.

   Only a pass held to the way asked is held to it (from 2026-12-11). A
   strategy that lays a pass whichever way the one before it left the
   tool, as lines back and forth are, tells its pass so
   (`Facts::held_to_way`, decision 0046), and the reading counts it among
   the passes that cut but neither among those held to the way nor among
   those against it; the note counts the passes held. A grain finish is
   asked a way for its turns round the steep rings (decision 0067), and its
   lines over the gentle ground go back and forth: the held grain job's 15
   of 125 passes noted, every one at 100%, were 15 of its lines, and none
   was true. Of its 2 turns, the one round the dish's outside is now noted
   at 99%, which is true: it goes round the way that climbs a hollow's
   wall, and round the outside the surface is inside it, as for the 3D
   spiral round a boss (the dish's 61%). Parallel, radial, morph, project,
   facing, slot, trace, chamfer and engraving are asked no way and are
   never read for one; a scallop or a contour asked both ways is not either.

   With a tool whose spindle turns counter-clockwise, a left-hand cutter's,
   climbing has the material on the left, and the strategies lay it so
   (`SpindleDirection::keeps_on_right`). The reading by the chip took the
   right as climbing whatever the spindle, so every pass of such a tool
   laid to climb read conventional and was noted (until 2026-12-11); its
   sides are now turned over first (`Asked::spindle`), and the note says
   which way the spindle turns. Read at the surface, the edge's way was
   always the spindle's (`edge_way`).
   `a_counter_clockwise_spindle_climbs_with_the_material_on_its_left` and
   the counter-clockwise case of
   `a_finish_is_held_to_its_way_at_the_surface_it_makes` hold both.

   The held passes job's flat, 1 of 3 at 73%, is true. The pass is a ring
   round a piece of floor 1.2 by 2.2 mm (the tool's centre) in a corner by
   the pocket's wall and the dome, helixed down to and cut once at Z10,
   clockwise. A flat finish clears each piece of floor as pocket clearing
   clears a level, in rings in from its edges wound with the material still
   to clear inside them on the right, which climbs that chip; but for a
   finish the wall the ring along the edge meets is outside it, on its
   left: conventional at the surface and to the chip the side takes off the
   wall alike. Its other two rings are wound so too, and are not mostly
   conventional. Winding a flat's rings the other way is a change to the
   strategy, and to the job's program, and is left to be decided.
   (2026-12-15: decided, [decision 0106](0106-flat-rings-climb.md): the ring
   along the walls now goes with them on the climbing side, and the job's
   flat has none of its 3 passes noted.)
6. **Turning back**: consecutive moves at a feed, both in material, whose
   ways where they meet, an arc's tangent, are more than a right angle
   apart; counted by the kind of the move turned into, and the time moves in
   material take on the machine over the time at the feeds asked, where a
   machine says how it moves. A figure only, with no note. Traced turn by
   turn on the example's roughing, its 1 757 turns back are an offset
   pocket's own way of cutting: 66 are between moves shorter than the
   program's resolution, 437 more between moves under a hundredth of a
   millimetre, and the rest between longer ones, most on the diagonal
   where each ring steps out to the next along a link, which the ring then
   leaves at 135°, and where its rings meet round the bosses. A note that
   fires on every offset pocket tells nobody anything, and any limit on the
   count would be a tuned number. A ramp back and forth turns back at
   every end by design too.
7. **A finish asked to rough** (CC245). For an operation that finishes a
   surface, one that does not clear material and follows the part down, how
   far and how long it cuts deeper than half its bit
   and than all of it, by the depth classes of decision 0056 and
   `load::deeper_than`. Noted past the whole bit. What a roughing leaves is
   not measured: the stock after each operation is kept, but measuring it
   against the part is the verifier's work for every column, not cheap. A
   2D operation or a hole's cuts to its depth level by level by design, and
   is not held to it: the sheet's bored holes and drilled ones went deeper
   than their bits and read as finishes before this.
8. **Entry feeds** (CC246). The share of the time in material on ramp and
   plunge moves, fed at the entry feeds. Noted past half: the slow feed is
   doing most of the work. A drill is left out: its plunge is its cut.

The reading's additions are small: three counts on each move, the side's
material at each flank as each sample reads it; each lift and the answer to
its one question; and the tool's underside, a thousand heights an
operation.

## Consequences

Generating in the app, reading on, on the kept jobs, before and after
(`worker::tests::generate_times`, release, this machine): rail-jig 17.93 s
and 17.95 s, sheet 0.73 s and 0.74 s, dish 4.52 s and 4.46 s, ops-3d 8.20 s
and 8.22 s, passes 20.92 s and 21.03 s, slotted 1.95 s and 1.97 s: within
what one run differs from the next.

Moves shorter than the program's resolution, a thousandth of a millimetre
in every profile built in: the example's roughing has 10 913 of its 310 081,
the post leaving out 7 264, every axis rounding to where the machine already
is, and writing 3 649 as a step of one thousandth; they come from pocket
clearing's offset rings stepping along the outline, as the to-do list has
it. Its finish has 27, the sheet's plate pocket 36 and block pockets 16,
ops-3d's parallel 1 and contour 3; the other kept operations none. They are
counted here, not changed.

The notes are judgements, not faults: a ramp's back and forth turns back by
its nature, and a lift the stock as it stood did not need may still clear a
clamp the job does not know.
