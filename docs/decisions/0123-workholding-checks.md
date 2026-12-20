# 0123 — Two workholding checks: a model cut loose, a clamp over air

**Status:** decided by the owner, 2026-12-20, as piece 4 of the shop-floor
plan; built on branch `workholding-checks`. No program changes.
· **Milestone:** unreleased

## Question

Nothing said when a cut set a part free. A profile round a part down
through the stock, with no tabs, leaves it loose while the tool still cuts
beside it: the cutter can catch it and throw it, or drag it into the cut.
CC259 says only whether tabs that were asked for still stand. Nor did
anything say when a clamp stood where an earlier setup had cut the stock
away, so that it pressed on nothing or on a thin web. Should the checks
read both, and how, without the user measuring anything?

## Decision

1. **CC121 fails an operation that cuts a model loose.** The stock is read
   before the setup's first operation and after each, as the simulation
   leaves it (`SetupResult::workholding`, `run::hold`). It is split into
   pieces (`Stock::joined`): each column's material, above the table and
   more than the job's tolerance thick, is joined to the material of any of
   the eight columns round it that it overlaps by more than the tolerance.
   A tab, a web left under a cut, or a bridge keeps the part and the stock
   round it one piece; a cut through the stock parts them. Across a corner
   counts, so a wall thinner than a cell running across the grid is not
   broken into crumbs: a slot a tool cut is many cells wide, so it never
   joins what it parts.
2. **What is held.** A piece is held where it reaches the edge of its block,
   as the block stands when the setup starts (decision 0108), beside the
   models and not under them: that is the stock round the parts, held
   however the stock is held, clamped at its edges, screwed down or pressed
   against a fence. A model laid against the stock's edge is not held by
   that edge once it is cut round, as the edge there is the model's own. A
   piece a fixture stands on, or touches, is held by it: a screw through
   the part, a clamp on it.
3. **What is said.** A piece of the part loose after an operation that was
   held before it was cut loose by that operation, which is failed, naming
   the models in it (a copy by its number where the setup holds several)
   and where, at the cut nearest it. It is said once. Waste with no model
   in it, a slug cut from a window, is not said, as decision 0120 leaves a
   window's slug to the user. A piece smaller than two millimetres square
   is not counted: the grid leaves crumbs of a cell or two at a fine wall,
   and a crumb is not a part. A part already loose when the setup starts
   was freed by an earlier setup, which failed for it, and is held now by
   whatever the user holds it with: it is not said again.
4. **Freed at the very end still fails.** A part freed only by the last
   pass of the last operation of the last setup that cuts it is loose while
   the tool finishes that pass beside it, leads out past it and lifts:
   an up-cut spiral lifts a loose part into the cutter as it goes. The
   program is checked as it will run, and from the moment the part is loose
   to the moment the tool is clear, nothing holds it. So it fails, as any
   other. A user who knows the part is held some other way says so (point
   5); one who wants it to come free at the end leaves an onion skin, a web
   thicker than the tolerance, which holds it and is taken off by hand.
5. **Held from below.** Routers often hold the stock from below: a vacuum
   table, double-sided tape, glue, screws through the part into the
   spoilboard. Nothing in a job could say so: a fixture is something to
   keep clear of, and none stands under the stock. A setup now has one
   switch, `held_from_below`, off by default, on its Fixtures tab in the
   app. With it on, CC121 is a note saying the part relies on the hold from
   below, and the program passes. It asks for no measurement: whether the
   hold is good enough for a small part is the user's to judge, and the
   note says to make sure. It is read only by the checks, so it changes no
   program and no run is made again for it (it is in the run's `read` key,
   decision 0086).
6. **CC261 warns of a fixture over stock cut away.** A fixture's foot is
   where it stands above the table over the stock as bought, read a cell in
   from its edge so that a cut grazing it is not counted. It rests on the
   highest stock under it: a column with no stock, or none within a
   millimetre of that, is air under it, as a millimetre is more than a
   clamp's foot gives or the stock gives under it; a column whose top piece
   of stock is thinner than half the stock's thickness as the setup starts
   is a thin web, the measure CC259 takes for a tab. The foot is read as the
   setup starts and after each operation, and said the first time either is
   found, with how much of it is over each and the thinnest web. As every
   operation keeps clear of its setup's fixtures (decision 0080), the stock
   under one can only have been cut by an earlier setup this one starts
   from; the reading after each operation stays, as it costs a few columns.
7. **CC121 fails and CC261 warns.** The checks' rule is that `CC1xx` fail and
   `CC2xx` advise: the loose part is the next failure after CC120, the
   clamp over air the next warning after CC260. The plan first numbered
   both after CC260; the owner chose CC121 for the failure, 2026-12-20.

## Considered

- **Held where a piece is the largest, or holds most of the stock.** A sheet
  cut into many parts with a narrow frame has its frame smaller than the
  parts together; the largest piece could be a part.
- **Held where a piece has stock outside every model, wherever.** A slug
  inside a part's window, or the waste between two parts joined to each
  other by tabs but to nothing else, would hold the parts; neither is held.
- **Only the setup's fixtures hold.** Most jobs list no fixture, or only the
  tall ones to keep clear of; the stock round the parts is held by clamps
  and screws the job does not know of. Reading only fixtures would fail
  every part of every such job.
- **A fixture kind "vacuum" or "tape".** A fixture is a body to keep clear
  of, placed by its footprint; a hold from below has no footprint, nothing
  to keep clear of and covers the whole stock. One switch says it.
- **Read every move.** Connectivity once an operation is enough: the piece
  an operation frees is freed by its last stretch round it, and the check
  names the operation, not the move. Read a move at a time it would cost a
  grid's worth of work for each of hundreds of thousands of moves.
- **Fail CC261.** A clamp over a pocket can still hold the stock beside it;
  how well is the user's to judge on the machine.

## Cost

One labelling of the grid's columns after each operation, in a few passes
over the columns and one over the triangles of the part where something was
cut loose; a few columns under each fixture. Where nothing lies beneath the
column tops, as in most stock, every column is one span and neighbours
always touch, so the labelling skips the overlap test; the rows are joined
in bands at once and then the bands' edges. Measured on 2026-12-20 in a dev
build, all of a run's readings together: the sheet example 6 readings in
234 ms, the passes job 20 in 757 ms, two-layouts 9 in 477 ms and two-sides
9 in 358 ms, two to four times less than before the quick path and the
bands.

## Where it is

`camcraft-sim`: `Stock::joined` and `Pieces` (`stock/pieces.rs`).
`camcraft-core`: `run::hold` (`Holding`, read as the run cuts;
`Workholding`, `Loose`, `Foot`), `SetupResult::workholding`,
`Setup::held_from_below`. `camcraft-session`: `workholding` (CC121,
CC261), added to the checks in `run::read_off`; `stage`'s `read` key. The
app: the switch on the setup's Fixtures tab.

## Revisit

When tabs are placed by hand, and a part is held by one only at a corner;
if a user's sheet shows a part said loose that its frame holds, or held
that came free.
