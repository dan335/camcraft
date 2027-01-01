# 0121 — The posted program in the app, linked to the path

**Status:** decided by the owner, 2026-12-20 (piece 5 of the shop-floor
plan); built on branch `program-view`. No program changes. · **Milestone:**
unreleased

The tab is called *G-code* since
[decision 0137](0137-what-each-operation-tab-holds.md), and an NC program's
panel opens it.

## Question

The app shows a setup cut, move by move, but not the program the machine
will run: to read it, a person posts it and opens the file elsewhere, and
nothing there says which line made which cut. On the shop floor the
question goes both ways: the machine stopped on line 4,812, which cut is
that; and the simulation shows a gouge, which line does it. How should the
app show the program, and tie its lines to the path?

## Decision

1. **A Program tab in the dock.** The dock opened has, over the timeline,
   two tabs: *Over time*, the graphs as before
   ([decision 0057](0057-the-analyze-tab.md), as moved by
   [decision 0093](0093-what-is-shown.md)), and *Program*, which puts the
   program where the graphs were, the timeline staying over it and the
   column beside it as it was, *At the playhead* included. Where the dock
   is too narrow for that column, *Program* is a fourth tab beside *Over
   time*, *At the playhead* and *Figures*. Which tab is shown is kept on
   the computer, as the others are.
2. **What it shows** is the setup's program as posting writes it for the
   machine the dock shows the run of (*as run on*): the first NC program
   that writes the setup on that machine, every file it writes of it, each
   named, with the same text byte for byte; or, where no NC program writes
   the setup there, one program for the default post at `G54`, and the tab
   says that is so. It is read only: it is posted again,
   never edited, and the tab says so. It is posted from the job as it
   stands, unless the run shown is out of date, when it is posted from the
   job the run was made from, so the text is what the simulation shows.
3. **Each line knows its move.** Lowering a path into instructions records,
   beside each, the moves of which operation it comes from
   (`camcraft_post::op::Source`, `lower_traced`), and the renderer records
   one for each line it writes (`render_traced`): none for the header, the
   footer, a tool change, the spindle, a retract between operations or a
   pause. A canned cycle's line drills a hole of several moves, and its
   source is that hole's whole pass, the moves that come to it included.
   The text is the same whether the sources are recorded or not: the
   golden hashes hold it.
4. **Reading back checks it.** The read-back that holds every posted
   program to its path (`readback::check_all`) records which move it holds
   each line to, and `readback::check_traced` holds the post's sources to
   that: a line the reading holds to a move must say that move; the lines
   on the way to a path's start may say its first move or nothing; a
   cycle's line, its hole; any other line, nothing. Where moves shorter
   than the program's last written place come one after another, the
   reading cannot tell which of them a line is for, and the line may say
   any of them (the test of such moves from a real roughing found this).
   Every program the app or the command line posts is now checked so,
   besides being read back as before.
5. **Line to move, move to line.** Clicking a line stops the playhead at
   the end of the move it does, a cycle's at the end of its hole, an
   operation's first move at the operation's start, and lights the line
   and the move: the move drawn in the view as what is selected is, with a
   dot at its end, while the tab is shown. Clicking does not select the
   operation, so reading lines does not change the panel or scroll the
   tab. One move can take several lines, a whole circle being written as
   two half circles: either line stops the playhead at the end of the
   move, the whole circle. The other way, the move under the playhead
   lights the line the machine is on: in the middle of a move, the line
   of it the playhead is along; at its end, its last line; for a move no
   line writes (one too short to change a written place), the line
   before. While it plays, and
   whenever the playhead moves elsewhere, the lit line is scrolled into
   sight if it is not.
6. **The tree.** Selecting an operation in the tree scrolls the tab to its
   first line, though selecting it also stands the playhead at its end
   where it was elsewhere: the selection wins that frame.
7. **Search.** A box over the text finds lines holding what is typed,
   letters of either case alike, marks them, says *3 of 12*, and goes from
   one to the next with the arrows or Enter.
8. **Large programs.** A finish can be millions of lines. The program is
   posted off the window's thread by the worker, once for a run and a job,
   and laid out in rows, each line kept by where it starts in the text.
   Only the rows in sight are laid out each frame
   (`egui::ScrollArea::show_rows`); finding a move's line halves the rows
   that move, as their sources come in the order the moves are cut; a
   search runs only when what is searched for changes.

## Considered

- **Matching lines to moves after the fact**, by reading the program back
  and walking the path. It is what the read-back does to check, but its
  answer is only as good as its tolerance, and a post that wrote a move
  twice or left one out would be matched to something anyway. Recording
  the source as the line is written, and checking that record, says what
  the post meant and proves the text does it.
- **A source carried in each instruction** (`Op::Feed { source, .. }`).
  Every match on an instruction would change, and the renderer's tests
  with them, for what is only bookkeeping beside the stream; a list beside
  the instructions keeps the stream as it was.
- **Posting on the window's thread when the tab opens.** Posting and
  reading back a long finish takes seconds; the window would stop.
- **Selecting the operation of a line clicked.** It would change the panel
  under the person reading, and the tab, following the tree, would scroll
  away from the line clicked.
- **Editing in the tab.** A program edited by hand is not what the job
  makes, and the next posting would undo it; the owner asked for read only.

## Where it is

- `crates/camcraft-post/src/op.rs`: `Source`, `lower_traced`, `Drilled`'s
  `first` and `last`.
- `crates/camcraft-post/src/render.rs`: `render_traced`.
- `crates/camcraft-post/src/readback.rs`: `check_traced`, `Does`, what the
  checker holds each line to.
- `crates/camcraft-session/src/post.rs`: `program_traced`,
  `setup_program_traced`, `listing`, `Listing`, `Listed`; posting checks
  every program's sources.
- `crates/camcraft-gui/src/playback/program.rs`: the tab, its rows and how
  it follows the playhead; `crate::dock` puts it in the dock;
  `Request::List` posts it in the worker.

## Revisit

- If a program grows past what a few hundred megabytes hold as text and
  rows, the rows could be read from the file in pieces instead.
- A program posted per tool on a control that changes no tool shows each
  file one after another under its name; if the owner wants one file at a
  time, a choice of file over the text.
