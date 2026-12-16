# 0108 — Heights and work zero are measured on the stock as it stands

**Status:** accepted, 2026-12-15, from the coordinator's brief for branch
`stock-as-it-stands`. A safety fix of two faults a bug hunt found in
0.24.0. Amends [0079](0079-material-beneath-the-top.md), which carried
what an earlier setup removed but laid the later setup out on the block as
bought, and [0101](0101-the-program-says-its-work-zero.md), whose lines
said the block as bought.

## Question

A setup's heights (`stock-top`, `stock-bottom`), its work zero on the
stock's box, and the lines each program writes about where Z0 is were all
taken from the block as bought. Two jobs showed what that does:

- **A block turned over.** A block 4 mm over a 20 mm part, faced 4 mm off
  from the top, then turned over by a setup that starts from the top one
  and zeroed on the stock's top. Its program said "Z0 is the top of the
  stock, 24 mm above the bed", and its cut-out, to 0.2 mm under the
  stock's bottom, went to Z-24.2. The block is 20 mm thick and rests on its
  faced side, so that is 4.2 mm into the bed, with the tabs in the air
  over it. Every check passed. Zeroed on the bed instead, with 2 mm over
  and 2 mm under the part, the facing of the turned block's new top cut at
  Z22, where the top already was, and the part came out 2 mm too thick.
- **Programs after a face.** A setup zeroed on the stock's top, posted one
  program for each operation or each tool. The first program faces the
  whole top 2 mm down. Every later program still said "Z0 is the top of the
  stock, 22 mm above the bed. Touch off Z on the top of the stock." On a
  control zeroed by hand before each program, the second tool is zeroed
  2 mm low and every cut of it is 2 mm too deep: the holes, and the
  cut-out 2.2 mm into the bed.

What should a setup, and each of its programs, measure from?

## Decision

- **A setup is laid out on its stock as it stands when it starts.** For a
  setup that starts from others (`starts_from`), each block is the box
  round what the setup it names left of it, read from the simulator, taken
  from that setup's frame into the layout's and turned into this one's
  (`run::standing_of`, `setup::prepare_standing`). A face of it within the
  job's tolerance of the block as bought is taken to be there, bit for bit,
  so a setup nothing was cut from lays out exactly as before. A block with
  nothing left of it has no box. A setup that starts from fresh blocks
  stands on them as bought.
- **What is measured on it.** Everything that tells where the stock is to
  a person or to a height: the stock's box a work zero is placed on
  (`Prepared::stock_bounds`), `stock-top` and `stock-bottom`
  (`Prepared::heights`), so every operation's heights and CC256's bottom;
  each block's top that 2D operations cut a group of blocks from
  (`Prepared::blocks_read`); the table the fixtures stand on; the 2D
  outline of the stock where none is picked; the stock's box in the
  command line's report (`stock`), in `camcraft picture` and in the app.
- **What stays the block as bought.** What the simulator lays: the grid,
  the part's surface on it, and the floor a millimetre under the block,
  where a column falls to when nothing is left (`Prepared::block_bounds`,
  `start::laid`), since the carried stock is that block less what was
  removed. The material a block is made of and its grain, read by its
  footprint (`chips::Stock::of`), and what the measurements kept for
  hand runs read (`proof.rs`).
- **X and Y are the same fault and are fixed the same way.** The box is
  round the stock that is left across as well as up, so a block an earlier
  setup cut all the way down at a side is measured where its stock is.
  Within one setup X
  and Y are set once, before anything is cut, so programs after the first
  measure only Z again.
- **A run refuses a layout on other stock.** A setup laid out on stock that
  is not what it is run from fails with `RunError::StandsOtherwise`: it
  would be measured on stock that is not there. The session lays it out
  again from what it is given, keeping the part's shadow; the app lays out
  a setup that starts from another on what the shown run of that one left,
  and on the block as bought until there is one.
- **What stood at each keyframe is kept.** A run keeps, before each
  operation and after the last, the box round what is left of each block,
  how many columns still reach the top the setup started with, and which of
  the stock's four corners still reach it all over, a square of 10 mm along
  each side (`run::Stood`, `SetupResult::stood`). The last is what a setup
  that starts from this one stands on (`Left::stood`).
- **Each program says Z0 against the stock as it stands when it starts.**
  A program's lines read the blocks' tops and bottoms before its first
  operation (`session::work_zero_at`). Where they lowered the top, the top
  is "the top of the stock as it now stands". Where Z0 is on the top the
  setup started with, and earlier programs of the setup cut it away:
  - all of it: "Z0 is 2 mm above the top of the stock as it now stands, and
    22 mm above the bed. Earlier programs cut away the top that Z0 was on.
    Touch off Z on the top of the stock and set Z to -2, or touch off on the
    bed and set Z to -22." Both are measured, so either can be used.
  - some of it: "Z0 is the top of the stock, 22 mm above the bed. Earlier
    programs cut away part of it. Touch off Z on the top of the stock at its
    front left corner, which is still uncut." The uncut corner nearest the
    zero, seen from above, is named; where none is uncut, "Touch off Z only
    where the top of the stock is still uncut."
  A setup posted as one program writes its lines once, as before.
- **CC257 warns of it.** A setup posted on its machine as one program for
  each operation or each tool, a later one zeroed on the top an earlier one
  cut some or all of away, gets a warning naming those programs. It is a
  warning, not a failure: the programs say how to set Z, and a control that
  keeps its zero between programs needs nothing. How a setup is split into
  programs is now part of what its checks are read from (`stage::PostRead`).
- **What a setup starts from reaches every one of its passes.** Its
  heights and work zero now depend on what the setups it starts from left,
  so in a setup that starts from others every operation's `passes` key
  holds `starts` (decision 0086), not only adaptive clearing's and a
  clearing of what was left. A change to a setup it starts from already
  kept none of its operations (`Against::standing`); now none of their
  passes is linked again as it was either, a finish's as much as a
  clearing's: each is made again. Its run stays drawn, out of date, until
  it is. A finer key, by the boxes the earlier run left rather than by
  what it was made from, would keep more; it is not needed for
  correctness and is left for later.

## Programs

Held programs move only where the stock as it stands differs from the block
as bought: in a setup that starts from one that cut its block's top or
bottom, or in a program after one that cut its zero's face. In every held
program that moved, only the second line about the work zero changed; no
move did. On Windows:

- `fixtures/jobs/two-sides.camcraft`: `top-02-rough.nc`, `top-03-walls.nc`
  (the face took the top away first); the four `bottom-*` programs (the
  block turned over is 40.1 mm thick, not 42.1, and its own face takes the
  top away before the others).
- `fixtures/jobs/four-places.camcraft`: `top-02-rough.nc`,
  `top-03-walls.nc` and the four `bottom-*` programs, as above (1 mm faced).
- `fixtures/jobs/two-layouts.camcraft`: `first-02-rough.nc`,
  `first-03-walls.nc`, `second-02-rough.nc`, `second-03-walls.nc`,
  `second-04-finish.nc` (the top lowered by the face before them).
- `examples/sheet.camcraft`: `top-02-plate-holes.nc` to `top-05-cut-out.nc`
  (the first pocket cut part of the top: touch off at the front left
  corner).

The first program of each setup, and every setup posted as one program,
did not move.

## Not done

- Heights read from the simulator are as exact as its grid: a face cut to
  Z20.637 was read as 20.638.
- The first line still names the setup's zero as placed, "stock, front left
  corner, top"; the second says where that is against the stock as it now
  stands.
