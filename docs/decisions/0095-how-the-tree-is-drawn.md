# 0095 — How the tree is drawn

**Status:** proposed, 2026-12-10, from the owner's words after using
0.23.0; built on branch `tree-look`, waiting on the owner seeing the
pictures. No program moves: this is the app's window only. ·
**Milestone:** after 0.23.0

## Question

The owner, 2026-12-10: "the tree is visually confusing. kind of a wall of
text. make it look better visually. easier to understand."

## What was so

Every row of the tree was the same size and weight of text. A group's
heading (Variables, Models, Layouts, Setups, NC programs) looked like one
more item, with the Job row above it as one more again. A + stood at the
right of most rows, a column of them down the tree. The same word stood at
several depths (*Models* as a group of the job and inside each layout), and
names repeat (a layout, its stock and its model are often called the same).
Second-rank words, a time, *untested*, a machine, ran on after each name at
whatever place the name ended. The status dot stood at the left of a setup's
and an operation's name, the playhead's mark beside it.

Counted on the pictures (`tree_look_*`, at the size the app opens at, 1280
by 820 points, but for the least window, 820 by 520; what is in sight of the
tree), before and after this record:

| State | Rows before → after | Words before → after | + before → after |
|---|---:|---:|---:|
| The jig as opened | 17 → 17 | 25 → 25 | 8 → 6 |
| Every section folded | 6 → 6 | 8 → 12 | 5 → 5 |
| The sheet example | 22 → 22 | 47 → 47 | 8 → 6 |
| Two setups generating | 20 → 20 | 38 → 38 | 9 → 6 |
| Simulate on, the playhead in an operation | 18 → 20 | 28 → 36 | 9 → 5 |
| The same in the light theme | 18 → 22 | 28 → 41 | 9 → 6 |
| The least window | 12 → 12 | 13 → 14 | 6 → 5 |
| The left column dragged thin (210 points) | 11 → 12 | 13 → 14 | 5 → 3 |
| A new job | 14 → 14 | 29 → 30 | 8 → 7 |

A row is a line of text in sight, a word a word of what is drawn in sight,
an operation's *1.* one of them; a + one drawn. More rows are in sight
where the rows are shorter (26 points, against 30 before), and with them
more words; the words rise too where a folded section says how many it
holds, and, in the two states with a second layout, where each setup says
which it cuts (counted with that, which came after). What falls is the +'s at
rest, and what the eye must sort: the five sections are headings, each row
has its picture, and the words beside a name stand in one column.

## What was decided

**Sections, not rows, at the top.** Variables, Models, Layouts, Setups and
NC programs are headings in the small spaced capitals the panels' own
sections use (`widgets::section_label`), each with a hairline and room above
it, and while folded how many it holds beside it in quiet figures (open,
they are in sight; a count beside every open heading was four more words
to read for nothing). Each still folds by
its twisty, is selected by a click, takes what is dropped on it, and has its
+, which always shows. The Job is the tree's title: its name in SemiBold,
its unit beside it.

**A picture for each kind.** Before each thing's name, a picture from the
icon font the app already ships (Lucide, ISC, `assets/fonts`), in the text's
quiet colour: a variable *(x)*, a model a box, a stock a wall of blocks (told from a model's box at a glance, which a solid block was not), a layout
panels, a setup three axes, an NC program a file of code. An
operation's says its family: a clearing (stacked layers), a 3D finish
(waves), a 2D outline (a curve), a hole (a ringed dot). A model laid in a
layout has the model's picture: it is the same model, as decision 0094 gave
it one word. The status colours stay for status: no picture is coloured but
a red one where its row is at fault.

*Note, 2026-12-11.* Four of these were changed after the owner asked what
the variable's *(x)* was: each picture was looked at alone at the size it is
drawn, without its name. The *(x)* read as text; a variable now has sliders,
a named number to change. The setup's axes read as a chart's corner; it now
has three axes with arrowheads. The finish's waves read as a sign (≋); it
now has a mountain, a surface's peaks. The hole's ringed dot read as a radio
button, a control; it now has a drill. The box, the wall, the panels, the
layers, the curve and the file of code were kept.

*Note, 2026-12-11.* A setup's fixtures now have rows of their own
([decision 0094](0094-tree-groups-and-drag-and-drop.md)), and a fixture
has a pin, a thing that holds work down. It was chosen from the same icon
font by drawing the likely ones at 14 px beside the tree's others: the pin
read at once and cannot be taken for the model's box or the stock's wall.
A magnet, a hand, a stamp, a nut and a lock were drawn too: the stamp and
the hand were not clear at that size, and the rest say something else.

**Status in one column.** A setup's, an operation's and an NC program's
status stand in one column at the right end of the tree, just left of the +,
the same way on every row; each says what it is on hovering, a setup's
opening its checks where they warned or failed, as before. The playhead's
mark moves to the row's left, in the twisty's room, so the two are never
read as one; it is drawn as the timeline's playhead, a head on a line in the
accent, so it is not read as a folded twisty either (a first try, the old
small triangle, was).

**Second-rank words in a second rank.** Times, *untested*, a machine, a
sheet, a work offset, a variable's value: right-aligned in their own column
against the status, in quiet text or figures, *untested* as a small outlined
pill and *no tool* on the warning's tint. In a narrow tree the name wins:
the second-rank words give way from the left, before the name is shortened,
and what gave way is said on hovering the row. An operation's place is drawn
quiet before its name; its label is still *1. rough*.

**A setup says which layout it cuts**, where the job has more than one: the
layout's picture and its name first in the setup's second rank (*board*, or
*board ×2, lid* where it stands several places), the first word to give way
in a narrow tree. With one layout in the job there is nothing to tell, and
nothing is said. The setup's panel says it too, above its tabs.

**Fewer + at rest.** A section's + always shows, and so does an empty
layout group's, adding being all there is to do there. Any other row's +
shows while the row is under the pointer, selected or has the keyboard; it
is there all the same, so Tab reaches it, the + key presses it and a click
where it stands adds.

**A layout's Stocks and Models** are small quiet lines in medium weight,
without a picture, shorter than a row: plainly not things. An empty one is
one line that says *none*, and still takes a drop and has its +.

**Lit across the tree.** The selected row is lit across the tree's whole
width on the accent's tint with the accent down its left edge, as a list's
selected row is; a row under the pointer is shaded, quieter. The setup the
view shows has its name in SemiBold and its picture in the text's colour,
and is not lit: only the selection is. Indent guides are gone: the pictures
and the indent say what holds what.

What stays as it was: clicking selects through the one way to select, a
right-click selects then opens the row's menu, dragging and dropping with
its lit rows, lines and carried label, the + key and Shift+F10, the thin
bars of a run in flight, and every row's label to a screen reader and to the
tests, a heading's in its own case.

*Note, 2026-12-11.* The owner: "not everything needs to be highlightable
and clickable right? like clicking on stocks group does nothing". So a row
lights under the pointer and takes a click only where the click does
something seen on that row. A layout's Stocks and Models are headings that
only fold: a click anywhere on one folds or opens it, as its chevron does;
it is never selected or lit as a row is, only its chevron brightening under
the pointer; to a screen reader it is a heading that expands. Holding
nothing, it has nothing to fold and answers the pointer only by its + and
its right-click menu, and the keyboard passes it by; holding something, the
keyboard reaches it, since folding is something to do, and Enter or Space
folds it. The five sections still select, opening a panel of their own
(*Add models* where there are none, *New layout*, *New setup*, *Add NC
program* and *Post all*, the list of variables); whether they too only fold
is one constant in the tree's code, `SECTIONS_SELECT`.

## Why

A tree is read by its shape before its words. Headings that look like
headings divide it into the five parts it has; a picture says what a row is
before its name is read, so a layout, its stock and its model called the
same are told apart; a status in one column is scanned down, not hunted for;
and second-rank words in a column of their own leave the names a clean left
edge. The panels on the right already speak this language (quiet capitals
over cards, a lit row in a list), so the window speaks one.

## What was weighed and not chosen

- **An icon in the status's colour** instead of a dot: the status would be
  read as the thing's kind, and the pictures would light up red and amber.
- **Two pictures for a model**, one in the job's Models and one laid in a
  layout: tried in thought, it says they are different things, which they
  are not.
- **Hiding a section's + until hovered**: it is where a new job starts, and
  must be found without searching.
- **Indent guides kept**: with the pictures, they add lines without saying
  more.
