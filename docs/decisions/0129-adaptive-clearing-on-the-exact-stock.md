# 0129 — Adaptive clearing on the exact stock

**Status:** built as part of the plan to make generation faster that the
owner approved, 2026-12-20. It moves posted programs. · **Milestone:**
unreleased

## Question

While adaptive clearing works out a level it asks the same thing over and
over: where does stock still stand? It asks at every step of a pass, for every
heading it tries, and between passes, to find where the next one starts and
whether the tool can get there without lifting.

Until now it kept the stock as a set of outlines, cut down after each pass,
and as grown copies of them, in square pieces. Every pass redrew the outlines
near it. That was most of the work, and each redrawing moved the outlines by
up to a drawing tolerance, so the answers were near, and near in a way that
depended on what had been asked before.

What should hold the stock, so that asking is cheap and the answer is right?

## What was decided

**1. The stock at a level is what it began as, less every move made in it.**
Nothing is redrawn. The outline the level began with and the list of moves
since are kept as they are, and every question is answered from those, to a
rounding (`LevelStock`, `strategy/adaptive/stock.rs`).

**2. A grid makes that cheap, and never answers for it.** Each square of the
grid is known to be all stock, known to hold none, or not known. Only in one
not known is the outline or a move looked at, and only those that cross it. A
trial that answered from the grid alone was fast but cut pockets and light
loads well under the load, as it read the tool's edge a hair outside where it
is; no point of a path comes from a grid square now.

**3. One question, everywhere the cut is measured: which arcs of the tool's
edge stand in stock.** The width of a step's cut, the limit, whether a move
takes anything and the chip ahead of the tool are all read from those arcs.
What a move takes along itself is summed from the same widths.

**4. A pass is from its first move that takes stock to its last.** A move takes
stock if it takes more than a sliver's width over its length; a sliver is half
the job's tolerance, and nothing else. The tool starts a pass at the last
place on its way in where it still stands clear of the stock, found by halving
between a place clear of it and one that is not. What a pass goes over and
then does not keep is put back into the stock.

**5. A pass starts along a line the tool has already stood clear on**: the edge
of where it could stand as the level began, and every pass since. The nearest
place where such a line meets stock is the next start. What was found at a
point of a line is kept until a move takes stock near enough to change it. If
stock is put back, every line is asked again, as what was kept was found on
the understanding that stock only goes.

A start that led to an empty pass is not tried again, but it now rules out only
itself. It used to rule out every start within a quarter of the tool's radius,
and some of those could cut.

**6. Between passes the tool stays down by the shortest way that keeps clear.**
A way is looked for from anywhere along the pass just cut to anywhere along the
line the next start was found on, and every leg of it is checked against the
stock itself. How far round it may go is as before.

**7. A lifted tool comes down only where no stock stands under it.** If there is
no such place beside the start, the pass is left out and that is said. The old
code stepped aside without asking, and at times came straight down into stock.

**8. A move fed as air keeps clear by all that may still move it**: smoothing,
arcs fitted after the pass is made, and the rounding of the coarsest post. So
the paths of the two adaptive clearings depend on the smoothing tolerance, and
changing it makes them again
([decision 0127](0127-everything-costly-is-kept-by-what-it-is-made-from.md)).
A test, `no_move_fed_as_air_comes_near_the_stock`, finds no stock within the
tool's radius of such a move on three made-up shapes, smoothed and not. It reads
the stock at points 0.01 mm apart, which can put it up to 0.014 mm further off
than it is. Read once more by a changed copy of the test, on points 0.001 mm
apart wherever stock was found that near, the nearest stock stood 0.0068 mm
outside the tool's radius with no smoothing and 0.17 mm outside with it. Taking
each point to be as much nearer as the spacing allows, none is inside it.
Stock narrower than 0.01 mm could still go unseen.

**9. Each slab is worked out once.** Its first pass used to depend on where the
slab above ended, so slabs were worked side by side and many of them then
worked again. It now starts by the slab's own shape alone, nearest its lower
left corner.

**10. What is left is told with the reason for each piece.** CC248 told one
reason for a whole level. It now tells, for each reason, how much was left: no
pass along it took any, taking it would go over the load limit, or no
room was found to go down to it. Which pieces are told goes by what is wider
than the job's tolerance, but how much is of the stock as it stands: the area
used to be of the piece less half the tolerance all round, 0.00014 mm² for a
post of 0.017. Where two such pieces are of the same stock, each has its share.

**11. The scorecard judges a short bite by what it can prove.** It reads a
simulated stock made of cells, and called a bite over the limit when its last
move was shorter than a cell. A bite that ends before eight cells is now
measured over a cell's diagonal more than it went, which is as much as the
cells can have hidden ([decision 0069](0069-what-adaptive-clearing-is-for.md)).

**12. A pass that ends over a film is counted, and not told.** Two widths say
how a pass ends. It is in air while less of the tool's edge than 2 % of the
load's arc stands in stock, 0.0002 to 0.0009 mm wide on the four jobs below.
It takes something while a move takes more than a sliver's width, 0.025 mm on
them. A film between the two is neither, so the pass goes on over it for more
than a tool radius and then ends (`idle_ends`). All of that stretch is cut
back.

| Job | Passes made | End over a film | End in air | Cut back over films, mm | Thickest film left there, mm |
|---|---|---|---|---|---|
| dish | 32 | 31 | 1 | 191 | 0.023 |
| slotted plate | 70 | 19 | 47 | 95 | 0.023 |
| pocket at a 0.6 mm load | 140 | 46 | 94 | 227 | 0.022 |
| gentle circle | 279 | 153 | 106 | 856 | 0.025 |

Nine of the eleven jobs below have such ends, and on none does a film thicker
than a sliver stand there. On the upper level of the pocket at a 0.6 mm load,
the one that was drawn, all are on the wall, where a curved pass runs out onto it.
The film stays in the stock's record, as it stays on the machine, so the next
pass along that wall can meet it. Before, there were almost none of these ends:
read from its code, the clearing then took the stretch it cut back out of its
record of the stock all the same. That this is why was not tried.

So it is an ordinary end, as one in air is, and there is nothing for a user to
do about it. CC247 and the scorecard's line on guards leave both out.

## What it does to the programs

Eleven jobs, before and after: the bowl is a 380 mm bowl roughed with a 6 mm
tool, and the rest are the held jobs and the made-up parts of
[decision 0066](0066-adaptive-clearing-without-hacks.md). Times are the
roughing's time on the machine as the run counts it. "Of limit" is the largest
cut as a share of the most a cut may be. "Left now" is the area CC248 tells,
summed over the levels, of the stock as it stands. The build before told the
area of each piece less half the job's tolerance all round, so its figures are
not set beside these.

| Job | Time, s | Lifts | Largest cut, of limit | Counted over | Left now, mm² |
|---|---|---|---|---|---|
| bowl | 8834.4 → 8884.0 | 129 → 133 | 0.56 → 0.52 | 0 → 0 | 0 |
| dish | 143.0 → 144.3 | 5 → 4 | 0.59 → 0.53 | 0 → 0 | 0 |
| ops-3d | 186.5 → 184.9 | 7 → 7 | 0.60 → 0.49 | 0 → 0 | 77.3 |
| slotted plate | 243.6 → 246.4 | 4 → 4 | 0.92 → 0.95 | 0 → 0 | 0 |
| light pocket | 601.0 → 595.4 | 4 → 2 | 1.90 → 0.49 | 1 → 0 | 5.7 |
| pocket at a 0.6 mm load | 160.2 → 153.2 | 2 → 2 | 0.44 → 0.44 | 0 → 0 | 0 |
| narrow channel | 73.9 → 74.4 | 3 → 3 | 0.49 → 0.62 | 0 → 0 | 0 |
| level of many posts | 658.6 → 688.5 | 2 → 3 | 0.61 → 0.62 | 0 → 0 | 0.4 |
| gentle circle | 266.0 → 261.1 | 1 → 2 | 1.08 → 1.08 | 2 → 1 | 0 |
| free ring | 7.2 → 7.2 | 1 → 1 | 1.05 → 0.85 | 2 → 0 | 0.1 |
| full-width pocket | 38.2 → 37.5 | 4 → 2 | 0.84 → 0.84 | 0 → 0 | 0.034 |

The time is the same on average (0.998 of what it was); the level of many
posts is the slowest against it, by 4.5 %.

- **The scorecard counts no move over the limit on ten of the eleven, and one
  on the gentle circle**, at 1.08 of the limit, where it counted two before. On
  the bowl and the light pocket it reads the stock more coarsely than their
  loads ask, and finds none over. The light pocket's one cut at 1.9 times the
  limit is gone.
- **The gentle circle's one is not over.** It was read on cells of 0.071 mm.
  On cells of 0.043, 0.021 and 0.011 mm the largest cut of the job reads
  0.98, 0.97 and 0.96 of the limit and none is over. Counted from the posted
  program alone, on points 0.002 mm apart, the cut that read 1.08 takes 0.98
  of the limit, and the most any one of its three moves takes is 0.99.
- **No short bite was found over the limit.** A short bite is judged from below
  (point 11), so one that is over can be counted as within. That covers 3,178
  of the 138,358 bites of the eleven jobs. The 38 told at more than half the
  limit, 36 on the gentle circle and 2 on the slotted plate, were counted from
  the posted program in the same way: the largest takes 0.90 of the limit, on
  the slotted plate, and the largest on the gentle circle 0.73. The other
  3,140 were not counted. Read by the scorecard with nothing allowed for its
  cells, the largest of them is 0.76 of the limit, on the bowl.
- **Two tests show that a cut is held to the limit**, each seen to fail with
  the limit it is for taken out or loosened:
  - A small way, along what is left between passes, is asked before it is cut
    (`within_limit_along`): `a_crescent_in_a_corner_is_left_for_the_limit_and_told_so`.
    With every way let through it fails with
    `assertion failed: cut.guards.count(Guard::SmallOverLimit) > 0`, and four
    older tests fail too.
  - A pass is held at each step (`steer.rs`):
    `a_pass_ends_where_going_on_would_take_more_than_the_limit`, which counts
    each move from outlines, not by the steering. With the limit half as much
    again it fails with `(1.4401000000001896, DVec2(-44.24687500000006, 0.0))
    over 1.1999999999999997`, and no other test of adaptive clearing does.
- **No lifted tool comes straight down into stock on any of the eleven.**
- The same program comes out at 1, 8 and 12 threads.

## How long working it out takes

The bowl's roughing was worked out with this change and without it, by turns,
three times each, at 12 threads on one PC. By the run's own timer for the
operation it took 12.7, 12.8 and 12.7 s with the change, and 36.8, 26.4 and
31.5 s without. Other programs were building on that PC meanwhile, which is
why the times without it differ so; it was not timed again on a quiet one.

## What is not solved

- A small pocket open on two sides, outside the eleven, takes 24.1 s where it took
  21.6: seven ways back of 23 mm are fed 0.2 mm up, where the tool lifted. Whether
  to stay down goes by how far the way is, not by which is quicker.
- The bowl lifts four more times than it did. Where two starts are nearly as
  near as each other, the passes come in another order, and some ways from one
  to the next are then longer than staying down allows.
- In a sharp corner of where the tool may be, a thin crescent of stock can
  stand round the tool. Every move into the corner meets all of it at once, over
  the limit, so it is left and told (the light pocket, 5.7 mm² in all). It
  used to be cut by one move at 1.9 times the limit.
- Among many posts the passes change lanes more often, and the busy level takes
  longer to cut.
- With feed from the cut on, a way across that passes close round stock is fed
  as a cut, not at the fastest feed, when smoothing is on and stay-down
  clearance is 0: drawn taut, it passes nearer the stock than point 8 lets a
  move in air be. None of the eleven jobs feeds from the cut, so the times
  above do not show it.
- A small piece between passes is sometimes left though it could be taken. A
  small way should be judged as all the tool does to reach and take the piece,
  not by the way along it alone. TODO.md has the cases.

## Two things its tests allow

- **Over carried stock, a cut may end a cell inside an edge.** Stock carried
  from another setup is given to the clearing grown by a cell of its grid, so
  never less than stands, and a pass starts where the tool touches it so. In
  the test of a band round a 6 mm hole the grid's cell is 0.0325 mm, and three
  of 2,718 cuts end inside the hole's 3 mm: at X2.3735 Y1.8042 by 0.0186 mm, at
  X1.8166 Y-2.3634 by 0.0191 and at X-2.3451 Y-1.8675 by 0.0022. The test allows
  one cell, for adaptive clearing alone.
- **Smoothing need not make an arc of a way fed as air.** Two legs become an
  arc where they bulge from its circle by no more than the smoothing, 0.1 mm in
  the test. Round the test's boss the ways in air go in a few long legs, half of
  them over 3.35 mm, and of the 45 pairs that follow one another the flattest
  bulges 0.114 mm. So none is an arc, as none was before this change, and the
  test asks for its arc of the ways kept off a block, which have three.

## What was tried and not kept

- **Answering from the grid alone** (point 2).
- **A rule for turning on at a sharp corner**, where a pass can turn away from
  the stock and go round in a circle. It is written and tested, and held back
  until it can be judged on its own.
