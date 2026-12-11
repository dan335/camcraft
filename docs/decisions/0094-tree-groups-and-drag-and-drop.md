# 0094 — A layout's groups in the tree, and dragging rows to where they go

**Status:** decided, 2026-12-10, from the owner's brief for the tree that
day; built. No program moves from it, but where a person's own drop puts
operations or setups in another order, or moves an operation to another
setup. · **Milestone:** 0.23.0

## Question

The tree said a layout's stocks and the models it lays in one list, each
with a quiet tag (*stock*, *part*) beside it, and a model laid in a layout
was called a part in some places and a model in others. Nothing in the tree
could be dragged but an operation. The owner asked for one word, for a
layout's rows in two groups, and for every row that has somewhere to go to
be dragged there, with a way by the keyboard for each.

## What was decided

**One word.** A model laid in a layout is a *model* wherever the app shows
it: the tree, its panel, *Add model*, the setup panel's *Models* tab, the
steps to undo, the help and the checks' words. *Part* is left for the
finished shape the cut is judged against. The job file's key stays
`[[layout.part]]` ([decision 0091](0091-layouts.md), with a note there),
and so do the names in the code.

**Two groups.** Under each layout, *Stocks* and then *Models*, each with
its +: Stocks adds a stock; Models offers each of the job's models the
layout does not hold, and model files, which are read into the job and laid
in it. Each group is shown when it holds nothing, folds as any group does,
and a click on it selects its layout, there being nothing of the group's own
to show. The layout's row has no + of its own now: what it added, its
groups add. The tags are gone.

**Dragging.**

| Drag | Onto | Does |
|---|---|---|
| a stock | another layout, its Stocks, or between its stocks | moves it there |
| a layout's model | another layout, or its Models | moves it, its transform with it |
| one of the job's models | a layout, or its Models | lays it there, as *Add model* does |
| a layout | a setup | places it, as *Add place* places one |
| an operation | between its setup's rows | puts it there |
| an operation | another setup, or between its rows | moves it there |
| a setup | between setups | puts it there |
| a layout | between layouts | puts it there |
| one of the job's models | between the job's models | puts it there |

Ctrl held copies a stock, a layout's model or an operation instead. A drop
is the document's command, the same code its menu item runs, and one step
to undo named for what it did (*move stock block to layout Layout 2*).

*Names.* A name the target has already is given the next one free: a stock
or an operation moved takes *Stock 2*, *finish 2* (as moving an operation
did already); a copy is named as *Duplicate* names one, *Stock 1 copy*,
where its own is taken.

*What depends on what is moved* is carried with it or the drop refused,
with why:

- A stock that is a box around or against models names them: it is
  refused where the target layout does not hold them (*lay it there
  first*). A sheet that lays models of its layout is refused as a move,
  since they would name a sheet their layout has not; a copy lays none.
- A model laid in a layout keeps its transform and its settings. Laid on a
  sheet the target has not, it stands where its transform puts it, one
  copy, and the log says so. A model is laid in a layout once, so a target
  that has it refuses. Moved, a setup that held it only through the first
  layout no longer machines it, and the log names each.
- An operation moved from a setup leaves that setup's NC programs' lists,
  as one deleted does. An operation dropped in a setup whose models it did
  not pick from is let go: the setup's checks say so, as they do after an
  ordinary edit that changes what a setup holds.
- A layout placed in a setup that names the models it machines names the
  new layout's models too, so they are machined as the setup's others are.
  Placing waits, and says so, while the setup's models are loading, since
  the new place stands clear of blocks that must be measured first.

*Order.* Where the job file keeps an order and nothing depends on it, rows
are put in order by dragging, or *Move up* and *Move down*:

- **Layouts** keep their order in the file; only the app's fallbacks read
  it (which layout is in hand with none chosen). Reordered.
- **The job's models** keep their order; nothing made reads it. Reordered.
- **Setups** and **operations**, as before.
- **A layout's stocks** keep their order and it counts: the first stock
  says the material, the grain and the metal, and blocks are numbered in
  it. Not reordered: a stock dropped among its own layout's says so.
- **A layout's models** keep their order and it counts: a sheet lays them
  in it. Not reordered, and said so likewise.
- **Variables** are kept in the file sorted by name; there is no order of
  a person's to keep.

*How it looks.* A drag starts once the pointer has moved a few points, so a
click selects and a double-click renames as before; nothing is selected
until the drop, which selects what was dropped. The row's name follows the
pointer, marked with a + while Ctrl is held, standing below the row the
pointer is over (above it at the foot of the tree), so what it is over
stays readable, the reason for a refusal with it. A line between rows shows a
place between them, a row or group lit outlined in the accent one it would
go into. A folded group or layout opens when the pointer rests on it, and
the tree scrolls near its top and foot. Where nothing would take it, nothing
lights and the pointer says not here; where something will not, why is
written under the label, and in the log if it is let go there. Escape, or a
release over nothing, puts it down. egui's own drag and drop carries it.

*Note, 2026-12-11.* The tree never renamed on a double-click, before this
record or since: a thing is renamed in the name at the top of its panel.
"A double-click renames as before" above is wrong in that; what holds is
that a click selects and a drag starts only once the pointer has moved.

*The keyboard.* Each drag is in the row's menu too: *Move to* and *Copy to*
another layout or setup, *Lay in* a layout, *Place in* a setup, *Move up*,
*Move down*, each greyed with why where it cannot go. Shift+F10 opens the
menu of the row that has the keyboard, under it, with its first item that
can be chosen holding the keyboard; the arrows go up and down the menu, not
to the tree under it, and Enter picks, into a submenu too.

**Not enabled.** A model onto a setup: a setup holds models only through
its layouts, and dropping one there would have to choose or make a layout
silently. NC programs: none of their rows is dragged. One meaning is plain
and could be built later: a setup dropped on an NC program adds it to that
program, as the program's own list does.

**While generating.** None of the commands a drop runs is refused while
setups are generating, so no drop is: a drop is an edit like any other.
A run under way is stopped from the first of its operations the drop
changed, those before it going on, and the setups it changes need
generating again, as after any edit; none changes a program silently.

## Why

One word for one thing: a person who adds a *model* and finds a *part*
does not know they are the same. The groups say what a layout is made of at
a glance, and give each its own + where the one + offered both. Dragging is
how a tree is reordered and filled everywhere else a person has used one;
the menu items make every drag possible without a mouse, and the shared
commands mean a drop and its menu item cannot differ.

## Later: a setup's groups (2026-12-11)

A setup now has two groups under it, built by the same rule as a layout's:
**Operations**, which holds the operations as the setup did, with its +,
reordering and dragging between setups as before, and takes an operation let
go on it, to its end; and **Fixtures**, a row a fixture, a click on one
selecting it (`Selection::Fixture`), which shows its setup's panel on the
Fixtures tab with its card brought into sight and its fixture lit in the
view. Fixtures' + offers what the tab's **Add** offers, and a fixture's
right-click menu its card's **Duplicate** and **Remove**. Each group shows
when empty and says *none*, as a layout's do; the setup's line that said it
had no operations yet is gone with it. The setup's own row has no + now,
as a layout's has none: its groups have them. Its right-click menu still
adds an operation, and the + key on it, or on it chosen, opens its
Operations' menu, opening the setup first where it is folded. It still takes a dropped setup, operation or
layout. No row was added for the layout a setup cuts: the setup's row
already names it where the job has more than one. Operations stand one
level deeper than they did.
