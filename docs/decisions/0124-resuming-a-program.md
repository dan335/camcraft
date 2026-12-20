# 0124 — Resuming a program partway

**Status:** decided by the owner, 2026-12-20 (piece 2 of the shop-floor
plan); built on branch `resume-from`. No program changes. · **Milestone:**
unreleased

## Question

A job stops partway: a cutter breaks, the power goes, a person hits the
stop to clear chips and the control loses its place. Running the program
again from the top re-cuts an hour of air, and starting it from a line in
the middle is unsafe: the line has no tool, no spindle, no offset, and the
modal state before it is whatever the control was left in. How should
camcraft write a program that starts partway and is as safe as one that
starts at the top?

## What the owner decided

- *Resume from…* on an operation, or at a point the playhead is on, posts a
  program that starts there.
- It starts with a safe preamble: units, work offset, the right tool and
  its length offset, spindle and coolant on, a rapid at the top of travel,
  across to above the point, then down at the plunge feed to the cut's
  height there.
- It is checked by the readback as every program is, and against the stock
  simulated up to that point. A start inside a ramp or a helix moves back
  to where the ramp or helix began.
- The command line has `--from-operation` and `--from-move`. The file name
  says where it resumes.
- It is offered only for the program run on the machine shown: the one the
  dock's Program tab shows ([decision 0121](0121-the-program-in-the-app.md)).

## Decision

1. **Where a move is.** A move is counted along its operation's path from
   0, as the Program tab and the playhead count them: move 0 arrives at the
   operation's start. The program resumed from an operation starts at its
   move 0, which is the whole operation. From the playhead, it starts at
   the move the playhead is on or has just finished, so it re-cuts a little
   air rather than skip a cut.

2. **Where the cut starts** (`camcraft_post::resume::start`). From the move
   asked:
   - In a hole a drilling drills, the hole is drilled again from its top.
     The program starts at the first rapid of the way to that hole that
     ends over it (where there is none, at the start of the way to it).
     The hole stays a hole: a drilling posted as canned cycles is still one
     cycle there.
   - In a plunge, a ramp or a helix, it moves back to the move where that
     way down began. The entry is made again as planned. It never feeds
     straight down partway along a ramp, which would plunge where the path
     chose not to.
   - Then, where the tool got to that point by a rapid, it starts at that
     rapid, so the program comes to it the path's own way.
   - Anywhere else, at the move asked. It never starts partway through a
     move, so never partway along an arc.

   Moving back never skips a move. Whatever moves it adds again were cut
   already, so they cut air.

3. **The preamble and the way down are every program's.** The resumed
   program is posted as any program is (`lower_traced`, `render_traced`),
   from a path that is the operation's from the start on, then the
   operations after it. So its preamble is the one every program has, on
   every built-in post profile: units, work offset, tool change and length
   offset, spindle, coolant, the tool raised the way the profile raises it.
   No G-code is written by hand.

   The path's first move is always at the operation's clearance height or
   above, as every operation's first move is. That matters: a renderer
   comes to a program's first move in whatever order is safe for what it
   knows. Where the tool is known to be at the top of travel (raised by
   `G53 G0 Z0` or `G28 G91 Z0`), it goes across at the top, then down.
   Where it is not known (after GRBL's stop to fit a tool by hand, the
   tool is wherever the person left it), it goes down to the first move's
   height, then across. So:
   - Where the start is a rapid, the path begins with a rapid to over that
     rapid's end at the clearance height, then the rapid, straight down to
     its end (`Resumed::approach` is 1; none where the end is no lower than
     the clearance height).
   - Anywhere else, it begins with a rapid to over the start at the
     clearance height (or the start's own height, if that is higher), then
     a feed down at the operation's plunge feed to where the start move
     begins (`Resumed::approach` is 2).

   The tool comes down to a point the run had it at, so the column above
   that point was cleared when the tool was there: the way down cuts
   nothing. (A first build started at the rapid itself, with nothing
   before it. On GRBL that went down to the rapid's end and then across at
   that height, under the clearance height, where stock or a clamp can
   stand. The test of every profile found
   it, and that test now checks that nothing goes across under the
   clearance height before the cut.)

4. **Checked against the stock and the fixtures there.** Before anything
   is posted, the way down is swept through the stock as the run left it at
   that point: the stock before the operation (the run's keyframe), cut by
   the operation's moves before the start. If the way down would cut more
   than rounding (a thousandth of a millimetre over one cell of the stock),
   or touch the stock at rapid, the resume is refused and says why. It is
   held to the setup's fixtures as CC117 holds every move of a program: the
   tool with its shank and holder, kept each fixture's clearance less the
   operation's tolerance. Its first move, which the machine comes to across
   from anywhere at its height, must be no lower than every fixture's top
   and clearance above it, and each move down the column to where the cut
   resumes must keep out of every clearance. A fixture in the way (an arm
   of a clamp over the column, a fixture taller than the clearance height)
   refuses the resume and is named. Then the program is read back and every
   line held to its move (`readback::check_traced`), as every program is; a
   program that fails is not written.

5. **The rest is the whole program's text.** From its first line of the
   move after the way down (the start, or where the start is a rapid, the
   move after it), the resumed program is the whole program line for line,
   the block numbers aside. The only differences are words of modal state
   the resumed program says again because it has not said them yet (a
   motion, G0 to G3, a plane, a feed, the length offset), at most three
   lines. A test holds this for every built-in profile, at the start of
   each operation, inside a helix and in the middle of a cut. Resumed at
   move 0 of the first operation, the program is the whole program but for
   the line that names it.

6. **Programs for each tool, or each operation.** Where the NC program
   writes a file for each tool or each operation, the resumed program is
   the file the operation is in, from the start on: what is left of that
   operation and the operations after it in the same file. The later files
   are not written again: posting writes them unchanged, and the app and
   the command line name them to run after the resumed program (`then` in
   the JSON report).

7. **The file.** It is named for the program it resumes, the operation
   (from 1) and the move it starts at:
   `<program>-from-<NN>-<move>.<ext>`, for example `top-from-02-418.nc`, or
   `top-01-T1-from-01-37.nc` where a program is written for each tool. It
   is written into the NC program's folder (or `--out`), beside its other
   programs, the same way posting writes a file: written beside it and moved
   into place, never over a file camcraft did not write unless told to
   (`--replace`, with `--post` or `--out` alike). It is not recorded in the job file and it changes no
   other program. Posting leaves it alone.

8. **When it is offered.** The app offers it on a setup that has been
   generated and passed its checks; the command line refuses a setup that
   did not pass unless given `--force`, as posting does. It posts for the
   machine whose run is shown (the dock's *as run on*), as the NC program
   the Program tab shows does: the first NC program that writes the setup
   on that machine, or the default post where none does.

9. **In the app.** An operation's menu in the tree has *Resume from here…*,
   which starts at the operation. The Program tab has *Resume from here…*,
   which starts at the move under the playhead. Either posts off the
   window's thread, then says what it will write, where, where it starts
   (and that it moved back, and why, where it did), and which files to run
   after it. It writes the file when told to.

10. **On the command line.** `camcraft job <file> --post --setup <name>
    --from-operation <number or name> [--from-move <n>]` writes the one
    resumed program in place of the NC programs, into the NC program's
    folder (`--out <dir>` in place of `--post`: into that folder). `--from-operation`
    takes the operation's name, or its number from 1. `--from-move` is the
    move from 0, and 0 where not given. `--output` names the NC program to
    resume where more than one writes the setup. The JSON report says what
    was written under `resumed`.

## Why

- Posting the resumed path through the same lowering and renderer as every
  program means every post profile gets a safe preamble for free, and a
  fix to one is a fix to both. A preamble written for resuming alone would
  be a second place where a tool change could be wrong.
- Moving back to where an entry began is what the owner asked for. It also
  means the program never feeds straight down where the path ramped, which
  a cutter that cannot plunge would not survive.
- Checking the way down against the simulated stock and the fixtures, not
  only against the path, catches what the reasoning in point 3 would miss
  if it were ever wrong: a stock that is not what was assumed, an earlier
  setup, or a fixture that overhangs the column above the tool's holder,
  which no planned move came near.

## What is not done

- Resuming at a line number of the program, rather than a move of the path.
  A line of the Program tab is a move (decision 0121), so the playhead does
  this in the app.
- Resuming partway through a move.
- Writing the later files again with the resumed one, or recording the
  resumed program in the job.
