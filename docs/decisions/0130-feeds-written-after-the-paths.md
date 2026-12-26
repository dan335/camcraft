# 0130 — Feeds are written after the paths

**Status:** built, 2026-12-24, as stage 5 of the plan to make generation
faster ("feeds written last"), on branch `feeds-last`. No program changes.
It does what [0127](0127-everything-costly-is-kept-by-what-it-is-made-from.md)
left undone.
· **Milestone:** unreleased

## Question

A feed is the setting changed most often once an operation cuts where it
should, and the one that changes least of it: the tool goes where it went.
Yet a changed feed worked an operation's paths out again, as every strategy
wrote numbers in mm/min into its moves as it laid them. How is a feed kept
out of a strategy's own paths, without moving a program?

## Decision

1. **A strategy says how a move is fed, not how fast.** Each move of its own
   path holds a `Rate` (`camcraft_core::path::rate`): which of the
   operation's feeds it goes at (cutting, finishing, plunge, retract, ramp),
   and, for adaptive clearing, what was found about it that a number is
   worked out from: the share of the chip load it takes, that it is in air,
   that it is wider than the load, that it goes down a slot. A strategy is
   given no feed. Its path is a `Toolpath<Rate>` (`RatedPath`), which nothing
   that wants a feed in mm/min takes; every other path is a `Toolpath`, as it
   was.
2. **One function makes a rate a number**, `mm_per_min`, given the rate, the
   two ends of the move it writes, and the operation's feeds with how fast
   its machine may be asked to go. A test over the source holds that nothing
   else asks it but the clearing's report.
3. **The numbers are written first, not last.** They are the first thing done
   in the *passes* stage of 0127, before the paths are kept to their heights
   and faces, put in order, lifted over tabs, fitted, slowed at corners,
   eased by the grain and linked. All of those read and write numbers, as
   they did, and none was changed. They cost little beside a strategy's own
   paths, and two of them decide where moves start and end by the
   numbers: fitting joins moves that go at one feed, and easing cuts a move
   where its feed changes. To write the numbers after them would have been to
   write each of them anew.
4. **What is reported of feeds is worked out where they are written**: how
   many of a clearing's moves were raised, held to the machine's fastest or
   slowed, which it fed as air, and a drilling's feed.
5. **Every feed first reaches the *passes* stage**, so a feed changed leaves
   an operation's target and paths, whatever its strategy: the cutting,
   finishing, plunge, ramp and retract feeds, the feed at corners, the share
   of the feed kept against the grain, and the spindle's speed. So do a
   tool's speed, flutes and presets (`ToolSpec::as_shaping`), and of the
   machine how fast it goes; its paths see only what holds the tool on it and
   whether it says how it moves (`Machine::as_shaping`), as without that
   nothing is fed from the cut. So do the preset an operation was given its
   settings from and the expressions its settings are worked out by: a stage
   sees what they come to, never them.
   Where corners are slowed (the angle, radius and distance) and whether
   feeds are eased by the grain reach *passes* and *paths* as before.
   An operation whose feed changed is `replanned` in the report.
6. **What comes after an operation sees its feeds only where they can move a
   cut.** A clearing of what the operations before it left, and a setup that
   starts from what another left, are made from the material, not from how
   fast it was cut. So an operation before them is in their keys without its
   feeds (`Operation::seen_after`), but where it is smoothed or uses the
   grain's direction: by 3, a feed may then change where its moves start and
   end, by no more than the tolerance they are fitted to, but not by nothing;
   it is then in them whole. The clearing is linked again over the same
   material; the setup is kept as it was cut.
   A setup's checks are read again all the same: they fail where what it
   starts from did not pass (CC116), which a feed can decide. So a setup's
   keys hold what it starts from twice: `starts`, everything read of those
   setups, and `from`, the material they left.

## What was looked at for 6

Everything from the numbers on was read for a place where one decides a
position. Fitting (`path::fit`, and the tangent fit) and easing
(`path::grain`) are the two. Slowing corners cuts moves by their shape
alone, whatever the feeds. The linker reads feeds only to write them; so do
trimming and the tabs. The simulator does not read them.

## The one place a rounding is held

A clearing held a move to the machine's fastest along the way it had laid
it, and its path may end a billionth of a millimetre short of where that way
starts. The way decides how much of the feed each axis takes, so the last
bits of the feed. So `Found::Chip` and `Found::Air` hold where the move was
found to start, and the feed is held along the way from there, as it was.
The lengths in a clearing's report are measured along the path as written,
and added up in one go where a clearing of several areas added up each
area's: their last bits may differ from what an earlier build reported.
No program does.

## What it does

The job it is judged by is `fixtures/bench/bowl-both.camcraft`. Before it, a
changed feed worked the changed operation's paths out again: about 35 s for
the adaptive clearing and 27 s for the 3D Spiral, where linking and cutting
either took under a second. Timed once with it, on a busy PC (2026-12-25), a
changed feed has the changed operation's paths ready in 0.16 s for the
adaptive clearing and 0.27 s for the 3D Spiral, where working them out from
nothing took 33 s and 39 s in the same run. That run then took 3 s to link and
cut the clearing and 11 s for the spiral, about as long as it took them from
nothing, and it is what a changed feed then waited for, until
[0131](0131-a-cut-kept-by-where-the-tool-goes.md). Most of the spiral's is
the reading of the chips as it cuts, which the app asks for: a build from
before this change took 3.3 s for it without that reading and 10.9 s with it,
on the same busy PC. How much more a kept path holds with a
rate in each move than with a number is not measured.

## Not done here

- A setup cut tool by tool has no stage keys (0127), so a feed changed there
  still works its operations out again.
- A clearing after an operation whose feed changed is linked again, though
  the material it meets is the same: a run keeps operations from the first
  up to one changed, and links or makes every one after it. Since done, with
  the changed operation's own linking and cutting, by
  [0131](0131-a-cut-kept-by-where-the-tool-goes.md): both are handed back.
- `linked` and `after` hold each operation before whole, for the same
  reason: nothing would be handed back by leaving the feeds out.
