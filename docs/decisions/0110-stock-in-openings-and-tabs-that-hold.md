# 0110 — Stock left in an opening no tool fits, and tabs that hold nothing

**Status:** accepted, 2026-12-16, from the coordinator's brief for branch
`left-and-tabs`, after a hunt through release 0.24.0 found two ways for a
part not to be made as asked while every check passed. Checks only: no
program changes.

## Question

A 4 mm square hole sunk 15 mm into a block and cut with a 6 mm tool is
reported: CC206 notes 14.8 mm² of stock left, up to 15 mm. The same hole
made through the block gives "all 33 checks passed" with a column of stock
20 mm tall standing in it. Two blocks of one model 4 mm apart stay joined
by solid stock; a 5 mm slot through a part, and an 8 mm bore through a tube
cut with 12 mm tools, are left full. All pass.

A cut-out whose Bottom is 2 mm under the stock's bottom, with tabs 2 mm
high, cuts the part free: the tabs' tops are at the stock's bottom. A
turned-over setup whose first side faced the block does the same, because
the stock is thinner than its box. Both pass.

## What was wrong

- **No part under it, nothing judged.** `Stock::verify` and
  `leftover_places` judge each column of stock against the part under it
  (`PartSurface::lookup`), and pass over a column with none. That is right
  for the waste round the part, which the user may cut off as they like.
  But a hole, a slot or a gap through the part has no part under it either,
  so stock standing there was never seen.
- **Tabs were not kept.** `add_tabs` placed the tabs and lifted the passes
  over them, and kept only how many there were. A tab's top is the cut's
  floor and its height, as the job guide says; nothing read how much stock
  stood under it.

## Decision

- **CC258, a warning**: stock left standing where the part has an opening,
  seen from above, that no tool of the setup fits into. The narrowest tool
  of the setup's operations, and of the setups it starts from, decides,
  drills left out: a drill cuts its own round hole and nothing wider. Where
  the tool's centre can stand its radius clear of the part, it fits; what it
  cannot reach from there is of four kinds, and three count:
  - a hole or window through the part that it does not fit into at all;
  - a gap or neck between two separate pieces of the part;
  - a notch that goes further in than the tool's radius past where the tool
    reaches.

  The fourth does not count: the rounded corner a round tool leaves in any
  inside corner. It touches the part in one piece and goes in less than the
  tool's radius. Stock in it is what CC206 notes in a blind pocket's corner,
  and a warning at every inside corner of every outline would say nothing.
  Stock counts where it stands more than the leftover limit (1 mm, a
  metal's own) above the part's bottom, or the stock's bottom where that is
  higher, and further than the verify budget from the part's wall, within
  which a column cannot tell stock from the wall. It is said as CC206 says
  its places, and the picture colours it as it colours other stock left.
- **Not "always" in a hole.** The brief asked for stock in a hole through
  the part to count always. A window cut out from the inside with tabs
  leaves its slug in the hole, held by the tabs, and the slug is waste just
  as the stock round the part is. Counted always, every such window would
  be warned of. So only what no tool fits into counts, in a hole as round
  the part. A window wider than the tools that the operations leave uncut,
  or cut short of its depth, is still not reported (see *Not done*).
- **Asked of the last setup.** A setup that another setup of the job starts
  from is not asked: a first side may leave a hole for the second side to
  cut through. The last setup of the chain is asked, of the stock all of
  them left, with the narrowest tool among all of them. CC206 asks each
  setup of its own part surface; for an opening, only the last setup knows
  whether it was made.
- **CC259, a warning**: an operation's tabs that hold less than half the
  height asked. `add_tabs` now returns where it put the tabs and their top;
  the planned passes keep them; when the operation is cut, and again when an
  operation kept from an earlier run is cut into other stock, the run reads,
  at each tab's middle, how much stock stands above the stock's bottom and
  under the tab's top, in the stock as it stands before the operation cuts.
  That is the stock carried from an earlier setup where there is one, so a
  block cut thinner from the other side is seen. It says how many tabs hold
  too little, the most any of them holds, the height asked, and where the
  first is: "4 of 4 tabs hold 0.0 mm of stock; 2 mm was asked".
- **The tab's height is still measured from the cut's floor.** Whether it
  should be measured from the stock's bottom is the owner's to decide.

## Where it is

`camcraft-sim`: `PartSurface::openings` and `Stock::left_in`
(`stock/openings.rs`), worked out on the grid's own cells, or on cells a
whole number of them across where the part's window with room round it
would be more than eight million. `camcraft-core`: `run/opened.rs` picks the
tool and the setup; `SetupResult::openings` and `opened`;
`OperationResult::tabs` (`TabsHeld`), read in `run/operation.rs`.
`camcraft-session`: CC258 and CC259 in `checks.rs`.

## On the held jobs

Of the sixteen held jobs, one is now warned of, and the warning is true.
The rail jig example (`examples/rail-jig.camcraft`) gets CC258: twelve
small round holes through its model, about 3 mm across, that neither of its
6 mm tools enters, 77.6 mm² in all, standing up to 50.86 mm. The job does
not drill them, so the program leaves them full; a user drills them
another way or adds a drill. No held job gets CC259. No program changes.

## Not done

- A window or gap wider than a tool of the setup that the operations leave
  full, or cut short of its depth, is not reported. Telling it from the slug
  of a window cut out with tabs needs the tabs' places in the check, or
  another rule; the owner may want it.
- The narrowest tool is the setup's, not the narrowest of the operations
  that cut at that place: a 3 mm tool used only for engraving makes a 4 mm
  slot one a tool fits into.
- The app's own stock view does not colour stock in openings yet; the
  command line's picture does.
