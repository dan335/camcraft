# 0045 — A gouge check on the part itself

**Status:** decided, 2026-11-21 · **Milestone:** 0.12

## Question

A program is refused if it cuts into the part. Until now the only check of
that on cutting moves was CC107, which compares the simulated material, a
grid of one height per column, with the part sampled on the same grid. Its
allowance is the tolerance, the smoothing tolerance and a whole cell, and it
judges a column against the lowest the part comes within that allowance
across, so that a cell straddling a wall is not a gouge
([decision 0003](0003-grids-only-for-stock.md) keeps grids for material). The
cell grows with the stock, to 0.3 mm on a full sheet against a tolerance of
0.01 to 0.05. What can it miss, and what should decide instead?

## What was found

Cut through the whole run by programs made by hand (`run::tests_gouge`), on a
100 mm block (pitch 0.071 mm) and a full 5 × 12 foot sheet (pitch 0.295 mm),
at a tolerance of 0.02 mm, CC107 passed:

- a rib or pin cut away whole when it is narrower than two cells: half the
  budget and the budget wide on both, and 0.5 mm wide on the sheet. From
  three cells across it is always seen: 0.21 mm on the block, 0.89 mm on the
  sheet;
- a cut 0.9 of the budget into the part's outer wall, 1 mm and 10 mm deep,
  on both: beside a column with no part under it the part is judged against
  nothing, so no cut there is a gouge, however deep. The same holds at a
  through hole's wall;
- a cut 0.1 mm into a flat face on the sheet, five tolerances deep, since its
  budget is 0.315 mm; the grid holds that cut's height exactly.

A real run faced a rib the budget wide away, and passed too. Nothing shipped
was found cut into this way, but the sheet example (pitch 0.26 mm) could not
have seen a profile running a quarter of a millimetre into a part's outline.

## Decision

**CC112 decides, on the part itself.** Along every move the program feeds on,
as posted (after linking, arc fitting and feed changes), the job's cutter,
shrunk all round by the slack, the tolerance and the operation's smoothing
tolerance, is dropped onto the part as the setup means to leave it; where it
comes to rest above the tool's tip, the tool is more than the slack into the
part, and the program fails. The finding names the first move, where, and
how far past the slack. A drill wider than its hole says so. The tool has
nothing added but stock to leave below nothing, which is a cut past the part
asked for. **CC226** drops the tool with the operation's stock to leave and
each group's own as well, and warns where it went into what it was to leave.

**The answer is exact, with nothing sampled.** For one triangle, the places a
convex tool can be while meeting it are the triangle with the tool turned over
added to it, a convex set, and the drop onto that triangle is its upper
boundary: a concave function of where the tool is seen from above, on the
convex region where the tool is over the triangle at all. Along a straight
move the tool's place and its tip's height are linear in how far along it is,
so each triangle's `g(t)`, its drop less the tip's height, is concave on an
interval and minus infinity outside it, and the move is in exactly where some
triangle's `g` is above nothing. A concave function's greatest is bounded from
what is known of it, so each triangle is decided by a bound that holds, not by
a sample:

1. only the triangles the tool could reach along the move are asked: from the
   part's index, those whose box meets the column the tool's widest circle
   sweeps, and whose highest point is no lower than the tip goes, less what
   holds the tool off; and of those, none further from the move seen from
   above than the tool's radius, and none whose highest point, less how far
   the tool's profile has risen where it is nearest the move, is below it;
2. `g` at the ends and the middle: where all three are finite, on each half
   `g` is no higher than the line through the other two carried on, so
   nowhere above `g(m) + max(0, g(m) − g(a), g(m) − g(b))`, and where that is
   not above nothing the triangle is clear;
3. otherwise that triangle is searched: the stretch where `g` is finite is
   narrowed from where it is not, and the stretch whose bound from the lines
   through its neighbours is highest is halved, until the bound is not above
   nothing, clear, or a point is above it, in; the check goes on until its
   greatest is within a ten-thousandth of a micron, so it says how deep.

It ends at rounding, and nothing is undecided: the halving of a stretch and its
limit, the warning for what was still undecided after it, and the promise that
nothing more than two slacks in is missed are gone. The condition is a convex
tool, which camcraft's all are: a bullnose, of which a flat and a ball mill are
two, and a cone, grown by stock to leave or shrunk by the slack alike. An arc's
`g` is not concave, so an arc is walked as chords each within a quarter of the
slack of it, point for point, and the chords asked with the tool shrunk by
three quarters of the slack, which holds the tool shrunk by the slack moved a
quarter of it; where that does not show the arc clear, a thirty-second, then a
256th. A property test holds the check and the makers to an answer worked out
apart from both, triangle by triangle by a fine scan and golden section, with
no bound.
**Cones are shrunk exactly.** A cone shrunk by a ball is a cone again, its tip
raised by the slack over the sine of its half-angle (less where a flat tip
takes it), so drills, V-bits, chamfer mills and thread mills are held to the
same rule. A cone grown is still refused.

**Cuts on purpose are declared by the job, never reported.** Stock to leave
below nothing is the operation's own tool. A 2D chamfer's bevels come from its
picked edges, its tool's cone, its width and its tip offset (`chamfer::bevel`);
a thread's from its picked holes, as its Top and Bottom take them, and its
pitch diameter offset (`thread::threaded`). Each is turned into convex pieces
of space no bigger than it, by a hair, and at most a quarter of the tolerance
smaller where a curve is made of planes, and the part's surface inside them is
carved away (`geom::carve`). Every operation of the setup may cut within them,
as before. What the strategies reported of their own cuts is no longer read:
`Meant` and the reports' bevels are gone, and CC107's own lowering of the part
reads the same declarations.

**CC107 stays, as a second opinion,** unchanged, its reach rule untouched.
Every test that runs both holds that a gouge it finds CC112 finds too.

**The moves checked are the engine's.** CC112 walks the moves the run made,
before the post rounds them to its decimals; it reads no program back, so the
rounding is not in its slack.

## The makers ask the check's question

CC112, run on what was shipped, found the rail-jig example's finish, a
Parallel, up to 0.0043 mm past its 0.05 mm tolerance into the part on 127 of its
cutting moves, the hinge job's on one by 0.0008 mm, and one link over the part
in a new Parallel and a new Spiral on `ops_3d`, from the linker's stay-down
transitions, up to 0.0022 mm past their 0.01 mm. The cause was one thing: each
laid a line on the part by dropping at points and accepted a span from its ends
and middle alone. That is not a bound: a span whose middle lies on the chord can
still go into the part elsewhere, a kink near one end up to twice as deep as the
middle shows, a step either side of the middle not at all.

So a move laid on the part is accepted only when the tool, shrunk all round by
the tolerance, swept along it, is shown clear of the part: the question CC112
asks, by the same code (`cutter::keep_out::KeepOut`). A span not shown clear
is split at its middle, an exact drop as before, and each half asked again,
down to the geometric limit, where a span still not shown clear breaks the
pass rather than be cut. The test at the middle stays: it bounds how far the
chord leaves stock above the part, which this question does not ask. The
makers ask it of the part as they see it, their own tool with its stock to
leave and groups, to the job's tolerance.

**What a maker knows is asked first.** A maker's span has the tool resting on
the part at both ends, where it dropped it or found it beside a wall, and at a
chord's middle it knows how far the drop there stands above the chord. Two
points `L` apart seen from above and `Δz` in height: the tool between, shrunk
by `s`, lies inside the tools at the two grown back by `e = max(r − √(r² − h²),
ρ(h)) + |Δz| / 2`, `h = L / 2`, `r` its widest radius and `ρ` how far its
profile rises from its tip. Where the tool as held is `p` below where it
would rest, `K ⊖ p` is clear there, so a stretch is clear when
`e ≤ s − max(p)` of its ends: with `p` nothing at the ends and known at the
middle, two of every three of a finish's spans are shown clear so, with no
triangle looked at. The rest are asked as the check asks.

**The linker asks it of the way it chose.** The lines laid on the part for the
linker to choose a way from are not asked; the way it takes is, each piece as
the check will ask it, and a way over the part not shown clear is split at its
middle, lifted onto the part there, at most twelve times, and taken where its
pieces are shown clear. Choosing first and asking after changes which link is
taken only where the way chosen goes in: on `ops_3d` one link in each of
Parallel, Spiral and a Parallel avoiding the dome, split rather than refused.

Who asks it: the line sampler every finish over the part uses (`Line`: Parallel,
and through it Spiral, Radial, Morphed Spiral, Project, Morph, Pencil's rings
beside its lines, and Scallop's passes round a wall with their sideways
probe); Pencil's own chords along its lines, which follow a valley found
across rather than a drop along a line, so stay separate but are split the
same way; Waterline's and Ramp's chords; and the linker's half turns between
zigzag passes, its links over the part and its helices beside a pass, each
piece asked whole as well as at its looks.

**What it costs.** Asked exactly, the question costs a fraction of what the
sampled check did, which made `ops_3d`'s Parallel finish 13.6 s from 10.0 s.
In release, the check included, against camcraft before it: `ops_3d`'s
Parallel finish 10.0 s then and 10.3 s now, its Spiral 10.7 and 11.2, a
Parallel avoiding the dome 11.7 and 11.8, one leaving stock 9.6 and 10.0; the
rail jig's finish 4.4 and 4.8, its 310 082-move rough 9.1 and 9.6; the hinge
job's finish 0.64 s either way. Moves change by a few: one more on three of
those four `ops_3d` finishes, a link split, one more on the hinge job's finish,
and 127 more on the rail jig's, the spans that went in split. The check itself asks about four and a half million single
triangles of a finish on `ops_3d`, under a second and a half of the machine's
time across its threads, where its drops took thirty-eight.

## A face past the tool's radius by rounding

**The fault.** On 2026-11-23 a move over `ops_3d`'s part, laid by work not
yet on `main`, was refused as 2.40 mm in. A 6 mm ball rested there on the top
edge, at 20, of an upright face at Y −13, its tip at (−21.3332, −10.05,
17.5454). Shrunk by the slack, 0.05, its axis was 2.950000000000012 from the
face seen from above: past its radius by rounding, and the slack clear of the
part. 0.11.1 has the fault.

**How it was found.** The move, cut down to the four triangles beside it,
became a test that failed; printing what each triangle was asked showed the
face `nearest` let through at 2.950000000000001 from the move, the profile
asked there saying nothing, the bound from the face's top standing 2.4046
over the tip, and the search answering that bound, where the drop onto the
face at the move's end was 5.96 below the tip.

**Why.** A triangle is asked when it is within the tool's radius and rounding
of the move. Before its drops are looked at, it is bounded by its highest
point: nowhere nearer the move than `apart` seen from above, the tool touches
it no lower than its profile where it is that far from its axis. Past the
radius the profile has no height, and the bound took nothing in its place,
as though the tool could touch the triangle with its tip: the face's top,
2.4046 over the tip. The drop onto that face is finite only within rounding
of the move's end, so the search along the move does not settle there, and
where it does not it answers the bound, which the check reported as depth.
The first touch asked the same.

**The fix.** The profile is asked no further out than the tool's widest
radius. Nothing of the tool is further out, so a triangle no nearer than that
is touched, if at all, by its rim. Every tool the check holds, a bullnose (a
flat and a ball are its two ends) or a cone, as it is, grown by stock to
leave or shrunk by the slack, has a profile that only rises outward, so its
height at `apart`, or at its rim past it, is the lowest it can touch the
triangle; the shank and holder are not in this check. Where a profile is not
one height for each radius, which none is yet, the bound is still nothing.
Which triangles are asked, and the search, are as they were. The move itself,
and the same tool level along the edge there, are tests of the check and of
the first touch; each test failed before. The makers ask the same question to
split their spans, so a false alarm there would have split a span for
nothing: none did on the example jobs, whose programs are byte for byte as
before. Nor does it cost anything: in release, the median of three runs, the
`passes` job 13.9 s before and 14.0 s after, `ops-3d` 5.0 and 5.2, each
within the spread of the runs.

## Still open

- The carved part has an opening where a declared cut takes the surface away;
  nothing is added there. A tool that cut past a declared face is found where
  it meets the faces the cut leaves standing round it, which a chamfer or
  thread cut deeper than declared does; one that dipped below the middle of a
  wide declared face without reaching them would not be: a 6 mm ball pressed
  0.06 mm into the middle of a 3 mm chamfer, its contact patch 1.2 mm across,
  touches neither edge the chamfer leaves.
- CC226 drops onto the part as modelled, not as meant: an operation leaving
  stock that runs over a declared chamfer is warned about there.
- Once CC112 has run on real jobs for a while, CC107 could stop failing a
  program and only show the material.
- A tool that is not convex, wider above than below somewhere, would need its
  drop split into convex pieces before this answer holds for it; camcraft has
  none.

## Later (2026-11-23)

A link staying down with an end off the part, beside a wall, is refused for
the part only where this question says the tool along it goes in. It was
also refused wherever the part along it reached above its lower end, a
stand-in from before the linker asked it, which kept such a link from ever
rising from beside a wall onto the part; that stand-in is kept only where the
surface the linker is given cannot answer the question, as a stand-in for the
part in its own tests can not
([decision 0050](0050-the-tool-surface-from-exact-crossings.md)).

## Leftover read across too (2026-12-03)

The note of material left more than 1 mm above the part (CC206) read each
column straight down. A cell straddling the sharp top of a steep wall holds
the height of the wall's top, though what stands in it is less than a cell
wide, while its own part height is a point down the face. On a user's job,
two copies of a bowl whose inside wall falls under a sharp rim edge, the note
counted 51 columns, the most 6.30 mm above the part, every one the last cell
on the wall before the rim's edge: the cell one row out was the rim, cut to
it, and one row in was cut to within 0.2 mm. A fine sweep of the posted
program reached each of them with the ball's very edge, its axis 4.71 to
4.76 mm away for a 4.76 mm radius. The note said these were "where the cutter
could not reach", which was not so.

**Leftover is now read across, within the reach gouges are**
(`PartSurface::reaching`, the check's budget). Where the part within the
reach stands more than the leftover limit above a column, the column is
beside a wall, and material there is measured above the highest the part
comes within the reach; elsewhere above the column's own height, exactly as
before. So material on a flat, or on a slope that rises less than the limit
within the reach, is measured as it was; material standing above the wall's
top, or wider than the reach beside it, is still counted, from the top
beside it within the reach. What is no longer counted is material within the
reach of a wall standing no higher than the limit above its top: the cell
straddling the wall's edge, and, at the foot of a wall, the strip within the
reach of it, as a gouge that near a wall is not counted either. The app
colours leftover by the same lookup, cell for cell.

The note itself, how much is left and where, is as
[decision 0076](0076-facing-turns-along-a-half-circle.md) left it; only what
it counts as left is read across.

Measured on every held job and the user's, by the build before and after,
in the columns of the simulator's grid CC206 counted before it said where;
no program changes, and every check passes as before:

| job | columns left, and the most, before | after |
|---|---:|---:|
| `fixtures/jobs/dish.camcraft` | 3,531, the most 1.76 mm | 3,113, 1.71 mm |
| `fixtures/jobs/grain.camcraft` | 4,566, 1.57 mm | 4,158, 1.51 mm |
| `fixtures/jobs/ops-3d.camcraft` | 7,283, 8.18 mm | 6,660, 8.18 mm |
| `fixtures/jobs/passes.camcraft`, block | 184,115, 12.00 mm | 182,914, 12.00 mm |
| `fixtures/jobs/passes.camcraft`, plate | 477,604, 10.00 mm | 470,513, 10.00 mm |
| `fixtures/jobs/passes.camcraft`, pocket | 7,570, 8.18 mm | 6,660, 8.18 mm |
| `fixtures/jobs/slotted.camcraft` | 22,054, 8.00 mm | 18,642, 8.00 mm |
| `examples/rail-jig.camcraft` | 12,954, 46.87 mm | 10,242, 46.62 mm |
| `examples/sheet.camcraft` | 93,882, 8.00 mm | 90,180, 8.00 mm |
| a user's bowl, one copy | 23, 4.04 mm | none |
| a user's bowl, two copies | 51, 6.30 mm | none |

The regression figures (`camcraft-session`'s `regression`), which judge the
material after each operation by the check's own lookup, are recorded anew:
of their records 48, in 37 tests, moved, each only in the material left above
the part, which falls by 0.6% to 5.7%, and one also in the most left anywhere
(a new 3D spiral on `ops_3d`, 8.1805 mm to 8.1794); their lifts, lengths fed
and lowest points are as they were.

Tests: in `camcraft_sim::stock`, a column straddling the sharp top of an 88°
wall is leftover by the column alone and not across, and material 2 mm above
that rim there is counted as 2 mm; an island on a flat, a band over a 30°
slope and a ridge beside the steep wall wider than the reach are counted as by
the column alone, but for the ridge's one column the wall's face is within
reach of. In `run::tests_spiral_3d`, on the made-up bowl of
`fixtures/stl/dish.stl`, whose inside wall rises up to 87° steep from its
floor to the rim's sharp inner edge: its 3D spiral leaves nothing over 1 mm at
the rim's edge by either reading, but leaves the ball's fillet in the corner
at the wall's foot. Of the columns there by the column alone more than the
limit above the part, the 418 on the wall's face, within 0.1 mm of the
floor's edge, where the face falls some 16 mm in a millimetre, are not
counted read across, and the 3,113 of the fillet beside them, out to 0.45 mm
over the floor, still are; no other column is read otherwise, and no column is counted that the
column alone does not count. (These are the held dish job's figures too.)

Counts quoted in other decisions (0060, 0062, 0063, 0065, 0076) are as they
were measured then, by the rule then.
