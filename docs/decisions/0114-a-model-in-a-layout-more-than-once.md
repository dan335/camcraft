# 0114 — A model in a layout more than once, and a part repeated

**Status:** decided by the owner, 2026-12-16 ("yes, build it"), built on
branch `repeat-models`. It supersedes the point of
[decision 0091](0091-layouts.md) that a model is a part of a layout at most
once (`RepeatedPart`); the rest of 0091 stands. No program held before it
moved.

## Question

A person imports a bowl and wants five bowls in one board. Two things stood
in the way.

- **A model was in a layout once.** Decision 0091 took a part of a layout to
  be known by its model's name: a stock's list of models, a setup's list of
  what it cuts, what is picked on the shape, and in the app what is
  selected, loaded and placed. Two parts of one model would have had one
  name, so the job file refused them. That was a shortcut, not a limit of
  the machine or of the sums, and the owner called it a stupid limitation.
- **Nothing repeats a part at positions a person chooses.** A sheet lays
  copies, but nests them itself; a setup's places repeat the whole layout,
  stock and all, as separate blanks.

## Decision

### A layout's parts are a list

The same model may be a part of one layout any number of times, each part
with its own transform and its own formulas. No name and no id is added to
a part: a part is known by its place in its layout's list. Whatever names a
model (a stock's `models`, a setup's `models`, a pick on the shape, a work
zero picked on the model) names every part of that model in the layout, as
0091 already said of picks: a pick is on its model wherever the setup has
it, at every place and every copy. A face picked once is cut on every part
of the model.

Copies of a model are numbered as before, and through the same list of
where copies stand (`Stand`, `Bodies`, `Seat`): place by place, at each
place across the model's parts in the layout's order, and within a part in
the order its sheet stands them. A job that never repeats a model numbers,
merges and posts exactly as it did.

A setup that cuts one of two parts of the same model and not the other is
not offered: two models of the same file do that, as before.

### What is refused

- **Two parts of one model whose copies overlap seen from above**, as the
  place has the layout (`PartsOverlap`, naming both as the app does,
  `'bowl'` and `'bowl (2)'`), when the setup is laid out. A pick is cut on
  every copy, so a copy's faces inside another copy would be cut through
  it, and a copy under another could not be reached. They are compared by
  the boxes round their copies, as places' blocks are (`PlacesOverlap`): a
  box is what a person can see and move clear, and never says two apart
  that touch. Parts of different models are not compared: a model split
  into its bodies lays them touching and overlapping, as it always has.
- **A model a sheet arranges is a part of its layout once.** The sheet lays
  as many copies of it as its part asks for and nests them itself; a second
  part of the same model, on the sheet or off it, is refused (`RepeatedPart`
  keeps its name and now says this). It is a narrower rule than 0091's, kept
  because the sheet's copies already repeat the part, and because the
  arrangement of a sheet stays keyed by its model.
- **A work zero picked on a point of the model** still needs the model to
  stand once in the setup (`ZeroOnCopies`, `NotOnce`); with two parts it
  stands twice and is refused, saying that the layout holds two copies.
  `MorphOnCopies` counts every part.

### A part repeated in a row or a grid

A part off a sheet has `repeat`: its copies across (along X), its rows down
(along Y) and the gap between one copy and the next. Each copy is the part
moved, never turned: the first where the part's transform puts it, each next
along X by the part's size as it stands plus the gap, each next row along Y
the same. They are `Stand`s like a sheet's copies, filled into the same list
of where copies stand, so everything that already counts, merges, picks and
cuts a sheet's copies does the same to these: a stock around the models
grows round every copy, a face picked once is cut on each, each operation
cuts every copy before the next starts, and a work zero on a point of the
model is refused. One copy each way is the part as before, its one copy
standing where it is bit for bit, and is left out of the file.

The pitch comes from the part's box as it stands, not a number a person
types, so a part turned or scaled keeps its gap. A gap is what a person sees
on the board between the pieces, and what leaves room for the cutter
between them.

Refused: `repeat` on a part a sheet arranges (`RepeatOnSheet`: the sheet
lays its own copies); copies across or down below 1, or more than
`MOST_COPIES` (1000) in all (`RepeatCopies`); a gap below 0, which would
overlap the copies.

### In the app

A model laid in a layout is a row of the tree for each part. The first part
of a model is shown by the model's name, the others with their number among
the model's parts: `bowl`, `bowl (2)`, `bowl (3)`. Each part's panel is its
own, and what is selected, loaded and placed is a part by its layout and its
place in the list. Removing a part brings the parts after it one place
forward, and what was loaded and placed for them follows them, so nothing is
placed again; an undo or a redo that adds or removes parts does the same.

- **Duplicate**, on a part's row menu and on its panel, adds another part of
  the same model at the end of the layout's list: turned and scaled as the
  part is, with its formulas but those of its position, and moved along X
  clear of every part off a sheet by 10 mm, rounded up to a whole
  millimetre (0.5 in, rounded up to a sixteenth, in a job in inches, from
  the starting table of decision 0113), as a place added is set clear of
  the others. A part a sheet
  arranges gives the sheet another copy instead. It waits, and says so,
  while the layout's models are still being placed, since there is then
  nowhere known to put it.
- **Adding a model a layout already holds** (the layout's *Add model*, a
  model's *Lay in*, dragging a model onto a layout) adds another part of it,
  as Duplicate does. A part dragged as a copy from another layout into one
  that lays its model already is set clear of its parts the same way,
  where it is off a sheet; moved, or into a layout without the model, it
  stands where its transform puts it.
- **Take out of layout** takes out that part alone; the model leaves the
  layout's stocks and the setups' lists only with its last part.
- A part off a sheet has **Repeat** rows on its panel: *Copies across*,
  *Copies down* and, once there is more than one copy, *Gap* (1, 1 and
  10 mm to start with, or 0.5 in in a job in inches, from the starting
  table of [decision 0113](0113-round-inch-starts.md); a file that leaves
  the gap out still means 10 mm). The tree shows the part once, with its
  count beside it (*6 copies*). Duplicate sets the new part clear of every copy.
  Putting a repeated part on a sheet takes its repeat away: the sheet lays
  its copies.
- Each is one step to undo.

## Not done

- A setup's `models` or a pick naming one part of a model and not the
  others.
- A row at an angle, copies turned one from the next, or a pattern round a
  centre.
- Moving the job file from names to ids. Names are the keys throughout the
  file because it is read and written by hand; a part needs neither.
