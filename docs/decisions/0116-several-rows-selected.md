# 0116 — Several rows of the tree selected at once

**Status:** decided by the owner, 2026-12-16, built on branch `tree-work`.
No program moves from it.

## Question

The owner, with six models in a job, wanted to select several in the tree
and delete them at once, "where it makes sense", with Shift and Ctrl as
anywhere else. The tree selected one row, and the panel and the view are
built round one selection.

## What was decided

**Clicks.** A plain click selects one row, as before. Ctrl+click (Cmd on a
Mac) adds a row to the selection, or takes it out where it is in it; the
one row selected stays. Shift+click selects every row from the row last
clicked without Shift to this one, in the tree's order. A right-click on a
row among several selected keeps them all, so its menu acts on them all;
on any other row it selects that row alone, as before.

**What goes together.** Only rows of one kind under one parent:

| Rows | Together |
|---|---|
| the job's models | all of them |
| a layout's models | those of the same layout |
| a layout's stocks | those of the same layout |
| a setup's operations | those of the same setup |
| a setup's fixtures | those of the same setup |
| setups, layouts, variables, NC programs | each among its own |

A Ctrl or Shift click on a row of another kind or another parent starts a
new selection there, as a plain click would. The job and the group headings
are never one of several.

**The lead.** What the panel and the view show is still one row: the lead,
the row last clicked (`Selection`, as it was). The others are held beside
it in the document, and hold only while it stays the lead: anything that
selects another row but a Ctrl or Shift click lets them go (a plain click,
a click on the tree's empty space, a command that selects what it made, an
undo). Escape keeps the lead alone. A row gone from the job drops out.

**What the panel shows.** The lead's panel, as for one row, with one quiet
line above it: *3 models selected*. Nothing is edited on all of them from
the panel; there is no panel of its own for several.

**What acts on all.** With several selected, the Delete key and the row
menu's *Delete* delete them all (a layout's models are taken out of the
layout, as their *Take out of layout* does, which acts on all too);
*Duplicate* copies each; an operation's *Turn off* or *Turn on* turns each
off or on. Each is one step to undo, named for the count: *delete 6
models*, *remove 3 models from layout bed*, *duplicate 2 stocks*, *turn off
3 operations*. One that cannot be done (a layout a setup holds and nothing
else, a variable a formula reads) stops none of the others: the rest are
done, and why it was not is said once in the log. Every other command of
a row's menu (*Move up*, *Move to*, *Lay in*, *Rename*…) acts on the row
right-clicked alone, as before.

**The Delete key.** It is new for one row too: it does what the row menu's
*Delete* does (for a layout's model, *Take out of layout*; for a variable,
the same question where a formula reads it). Not while a field holds the
keyboard, a menu is open or a question waits.

**Not done.** Dragging several: a drag carries the row grabbed alone, as
before, and its drop selects it alone; carrying several at once into a
place that takes them is left until it is wanted. Shift+Up and Shift+Down:
the tree's selection does not follow the arrow keys, so there is nothing
for Shift to extend, and Up and Down, with Shift or without, already step
the playhead between operations while a setup plays back. Ctrl+A was not asked for.

## Why

One row leading keeps every panel and the view as they are, so the change
is the tree's and the document's alone, and nothing that reads the
selection can be wrong about several. Rows of one kind under one parent are
what one command can mean the same thing for: deleting a model and an
operation together, or operations of two setups, would make a step whose
undo name and refusals say nothing plain. One step to undo for all of them
is what a person who deleted six models with one key expects one Ctrl+Z to
put back.
