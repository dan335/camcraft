# 0120 — Tabs are the layout's, and every operation leaves them

**Status:** decided by the owner, 2026-12-19; built on branch `layout-tabs`.
Programs with tabs change. · **Milestone:** unreleased

## Question

Tabs were a setting of an operation (`passes.tabs`), and only a profile
used them: a pocket or a roughing operation given tabs kept them, unused.
So a part cut out with tabs by a profile could lose them to an operation
before it: an adaptive clearing round the part to the stock's bottom cut
away the stock the profile's tabs were to stand in, and nothing held the
part. Should tabs belong somewhere else, so that every operation leaves
them?

## What they are for

A tab holds a model to the stock round it when a cut frees it. That is a
property of where the models stand in the stock, not of one cut: every
operation that cuts round a model must leave the tab, or the tab is not
there for the one that frees it. The layout is where models stand in their
stocks ([decision 0091](0091-layouts.md)), and every setup that holds a
layout holds its models where it says. So tabs are the layout's.

## Decision

1. **A layout says its tabs** (`[layout.tabs]`): `width`, `height`,
   `spacing`, `shape` as before, and `openings`, whether the holes and
   windows through a model get tabs too (off by default: a slug freed from
   a window is waste unless the user says to hold it).
2. **A tab is a solid**, worked out once a setup, from the models' outline
   seen from above as the setup holds them: a bar `width` wide, square to
   the outline, from half its width inside the model out until it meets
   another model's outline or leaves the stock, standing `height` high
   (a triangular one with 45° sides) on the stock below it (point 3).
   Square to the outline is taken across the tab's width, from the outline
   a width before its middle to a width after, so a corner or a ragged
   edge leans it no further than its neighbours do. They go evenly round
   each outline, about `spacing` apart and at least two to it; an outline
   shorter than two tabs' width gets none, and CC260 says so.
3. **A tab stands on the lowest stock left where it is**, in the stock as
   the setup starts, and its height is measured from there, not from a
   cut's floor. Decision 0110 left where it is measured from to the owner;
   it is decided here, because a tab is now one solid for every operation,
   and the operations' floors differ. For a block as bought that is its
   bottom, so a cut whose Bottom goes under it no longer cuts its tabs
   away; for a block turned over onto a faced side, that side; where an
   earlier setup cut round the part part way from the other side, the web
   it left, which the cut-out from this side goes through. It is read at
   the tab's middle, and never under the block as it stands when the
   setup starts ([decision 0108](0108-the-stock-as-it-stands.md)).
4. **Each operation leaves them the way it plans.** The clearings that plan
   round fixtures (adaptive and 2D adaptive, pocket clearing, a 2D pocket)
   go round the tab solids as they go round a clamp, with no clearance, so
   they clear right up to them. Every other operation but a drilling rides
   over them: a cutting move near a tab is lifted to clear it by the tool's
   radius round it, the old lift made general, and a link crossing one is
   raised over it. A drilling is left as it is: a hole is where the user
   put it.
5. **CC259 is the setup's**: it reads, at each tab's middle, the stock
   standing between the tab's bottom and its top in the stock the setup
   leaves, and warns where less than half the height asked is left.
6. **Job format 6.** A format-5 profile's tabs move to every layout its
   setup holds, the first profile's where two ask, an inside profile's with
   `openings = true`, as they held the slug it cut out of a window; any
   other operation's tabs are dropped, as they did nothing. Each is said in
   a note.

## Considered

- **Keep them an operation's, and give them to every strategy.** Each
  operation would place its own tabs, and two operations with different
  tabs, or one with tabs and one without, would cut each other's away. The
  tabs would have to agree in every operation by hand.
- **The setup's.** A setup can hold several layouts, and the same layout at
  several places; tabs that follow the models belong with the models.
  Several setups that hold one layout, top and then bottom, want the same
  tabs.
- **A tab at the cut's floor, as before.** Every operation has its own
  floor; a solid tab needs one bottom, and the lowest stock is the one
  that holds the part.
- **The stock's bottom, always.** It was tried first: a part cut part way
  round from each side, as `two-sides` is, had its tabs where the first
  side had cut the stock away, and every tab held nothing.
- **Tabs only where the user picks them.** Picked tabs are worth having
  later, beside these; evenly spaced tabs need no picking and are what a
  hobbyist asks for first.

## Programs

Every program cut with tabs changes, as it is meant to. Of the 22 held
jobs, three programs move, each a profile's, and are recorded anew on
Windows and on Linux: `grain-walls`' and `two-sides`' cut-outs now ride
over bars square to the outline from the lowest stock, where they rode
over a stretch of the cut at its own floor; `passes`' profile round two
blind pockets has no tabs now, as a blind pocket holds nothing and its
tabs went round the block's outline, where it does not cut. Every other
program of those jobs, the clearings and contours before the cut-outs
among them, is the same, and so is every program of the other 19.
`turned-over`, measured by tests and not held, has its tabs on the faced
side its bottom setup rests on.

## Where it is

`camcraft-core`: `job::Tabs` and `Layout::tabs` (`job/layout.rs`);
`path::tabs`, the solid (`TabBar`), its placing (`place_on_ring`) and the
lift over it (`lift_over`); `run::tabs::SetupTabs`, worked out once a
setup; `Fixtures::reach_with` adds the tab solids to what a clearing goes
round; `SetupResult::tabs` (`TabsHeld`). `camcraft-session`:
`checks::tabs_hold` (CC259, CC260). The app shows them in the layout's
panel.

## Revisit

When tabs are picked by hand; when a clearing should leave a margin round
a tab for the finish to take; if a user's part shows a tab where it should
not stand.
