# 0091 — Layouts: material and the parts laid out in it

**Status:** decided, 2026-12-09, the plan the owner approved that day;
built in five stages, as the *As built* sections say. No program held
before it moved. Its rule that a layout or a model shown again is framed
afresh was overturned by [decision 0093](0093-what-is-shown.md), and its
word for a model laid in a layout by
[decision 0094](0094-tree-groups-and-drag-and-drop.md). Its rule that a
model is a part of a layout at most once (`RepeatedPart`) is superseded by
[decision 0114](0114-a-model-in-a-layout-more-than-once.md): a layout's
parts are a list, and the same model may be in it any number of times,
but on a sheet once. ·
**Milestone:** 0.22.0

**The word, since.** This record calls a model laid in a layout a *part*,
as the job file's key does (`[[layout.part]]`). The app does not: since
2026-12-10 ([decision 0094](0094-tree-groups-and-drag-and-drop.md)), in the tree, the panels, the help, the steps to undo and the
checks' words, a model laid in a layout is a *model*, and *part* means
only the finished shape the cut is judged against, as in *below the part*
or *Verified*. The owner asked for one word for one thing: a person adds a
model and finds it under a layout, and was given a second name for it
there. The key and the code's names (`LayoutPart`, `parts`) stay, so no
job file changes. Where this record says *part* of a layout, read *a model
laid in it*.

## Question

A job has five models and two setups. The first setup cuts models 1, 2 and
3, the second cuts models 3, 4 and 5, and model 3 stands in another place,
turned another way, in each. A job cannot say that: a model has one
transform, in the job's one set of coordinates, and every setup sees it
there. A setup chooses which models it cuts, which way up the whole job is
and where its work zero is, and nothing else about where anything stands.

The same gap shows a second way: four of the same board cut at once, each at
its own place on the bed, cannot be said either, short of making every model
four times and picking every face four times.

Where does a model's place belong, what owns the material, and what does a
setup hold?

## What is so today

- **A model carries its transform** (`ModelDef::transform`), and is loaded
  and placed once for the whole job.
- **A stock is a rule, not a block.** "Around the models", or a box of a
  fixed size placed against them, names its models or, naming none, means
  the models of whichever setup uses it. So one stock used by two setups
  that cut other models is two blocks, and the app's stock panel works out
  one block for each setup that uses it.
- **A sheet that arranges its parts is a stock that places models**: it
  lists its parts and their copies and works out where each stands
  ([decision 0031](0031-arranged-sheets.md)). A model on a sheet may have no
  position of its own, may be on one sheet only, and a setup that cuts it
  must use that sheet. Three rules hold those two ways of placing a model
  apart.
- **A setup that starts from what another left** (`starts_from`,
  [decision 0079](0079-material-beneath-the-top.md)) needs the same blocks
  with the same parts in the same places in them. Because a stock is a rule,
  the run has to work each block out twice and refuse where they differ
  (`RunError::StartOtherBlocks`).
- **A pick is kept in its file's coordinates**, by its model's name
  ([decision 0002](0002-feature-references.md)), and is found on the model
  wherever that is placed. So nothing picked depends on where a model
  stands.
- **A model used as a fixture** stands where its model's transform puts it
  ([decision 0080](0080-fixtures.md)), though a fixture is otherwise the
  setup's own.

## The design chosen

Three things, each owning what is its own.

- **A model is a shape**: a file or a box, the body of its file, an STL's
  units. It has no transform and stands nowhere.
- **A layout is material and the parts laid out in it.** It owns its stocks,
  and its parts: each part a model and where it is, its position, rotation
  and scale, all three, in the layout's own coordinates. A part on a sheet
  has no position, since the sheet works it out, and may say its copies and
  the turns it may be laid at, as a sheet's part does today. A model may be
  a part of any number of layouts, placed and scaled as each says.
- **A setup holds layouts on the machine.** It has a list of places; each
  place names a layout, says which way up it is, and where it stands on the
  bed. The same layout may be named several times, so four of one board cut
  at once is one layout at four places. The setup keeps its work zero, one
  for the whole setup, its fixtures, its operations and `starts_from`.

Which way up is the setting a setup has today (`Orientation`: which of the
block's six faces is up, and which of four quarter turns it is spun to),
moved from the setup to the place. A place is that and a position, and no
other angle: a block spun by 30 degrees on the bed is no longer a box square
to the machine's axes, and the simulated stock and the carrying of material
from one setup to the next both rest on blocks that are. Parts inside a
layout are not limited so; they turn to any angle, as a model does today.

A setup as it is today is one place, the way up it has, at no offset. That
is how every job written before this is read, and why none of its programs
moves.

### Why the stock is the layout's

Every kind of stock is measured from placed parts or places them. A block
around the parts and a box placed against them are nothing without the
parts' places; a sheet decides its parts' places. So a stock cannot be
described apart from a layout, and a layout that is cut has a stock. They
are one thing, as they are one thing on the bench: a board, and the parts
drawn on it.

Owned by its layout, a stock is a block and no longer a rule: it is worked
out once, from the layout's parts. Two setups that hold the same layout hold
the same block, by what they are and not by a check.

### What follows

- **`starts_from` is said by layouts.** A setup that starts from another
  holds the same layouts as many times each, and each of its places takes up
  the material its fellow left: the first place of a layout from the first,
  the second from the second. Each place may be turned over and stand
  elsewhere, so four boards are each flipped where they stand. The check
  that blocks match to the bit falls away, with its error.
- **The rules that held a sheet and a transform apart fall away**: a model
  on two sheets (it may now be a part of two layouts, so nested on two
  sheets), a setup that cuts a sheet's model without the sheet, and a
  position on a sheet's part, which has none to give.
- **A pick is on its model wherever the setup has it**, at every place and
  every copy, which is the rule a sheet's copies follow today: one pick cuts
  them all, and an operation runs along its picks place by place. A work
  zero picked on a model still needs the model to stand once in the setup.
- **Paths are worked out over everything the setup holds, together**, as
  they are over a sheet's copies today. So a link from one board to the
  next, a fixture between them and the travel are all checked and timed.
  Four of a layout take about four times as long to work out; working one
  out and repeating it is not done here.
- **A setup may cut only some of its layouts' parts**, as it may today on a
  sheet, where the rest stand as material, neither machined nor checked
  (CC225). It says which models; saying none means all.
- **A fixture that is a model says where it stands itself**, on the bed, as
  a fixture is the setup's own. The same vise can then stand elsewhere in
  another setup.
- **The work zero** is found as now: the bed's own zero, a point on the box
  round all the setup's stock or all its parts, or a point picked on a
  model.

## What was weighed and not chosen

- **Layouts beside stocks, both at the top of the job**, a layout only a
  choice of models and their transforms. The stock would still be a rule
  worked out again for each layout that used it, a sheet would still be a
  stock that places models beside a layout that places models, and a setup
  would name a layout and stocks that have to agree with it. It keeps the
  knot and adds a node.
- **Stocks and a layout under each setup.** A block outlives a setup: a top
  and a bottom setup share one, and the second starts from what the first
  left of it. Under the setup it would be written once for each and have to
  be kept the same by hand.
- **A transform for each model in each setup, and nothing else changed.**
  It answers the first case only. A stock would stay a rule, the same board
  could not be repeated, and a part moved in one setup and not in the one
  that starts from it would leave the carried material standing where the
  part no longer is, with nothing to say so.
- **Scale kept on the model**, as what the part is rather than where it is.
  The owner chose the whole transform on the layout: one place to look for
  everything that changes a model's points, and a model that is only a
  shape.

  *Note, 2026-12-11:* the owner has since given a model a rotation and a
  scale of its own, for a file drawn the wrong way up or at the wrong size.
  A layout's transform is added to them. See
  [decision 0099](0099-how-a-model-reads-its-file.md).
- **Any angle for a layout's place.** Set aside for the reason above.
- **The name.** "Layout": the parts are laid out on the board. "Workpiece"
  is used by some for the raw material alone and sits badly on a sheet of
  thirty parts; "arrangement" says only the sheet's kind; "placement" is one
  part's place, not the whole.

## The job file

A new format, 4 ([decision 0047](0047-a-saved-job-keeps-its-meaning.md)):
one migration step, with its tests, and builds before it do not read a job
written in it. A sketch; the keys are settled with the step, in stage 2:

```toml
[[model]]
name = "bracket"
path = "bracket.step"

[[layout]]
name = "board"

[[layout.part]]
model = "bracket"
transform = { position = [60.0, 5.0, 0.0], rotation = [0.0, 0.0, 30.0] }

[[layout.stock]]
name = "block"
kind = "around-models"
margin = [2.0, 2.0, 2.0]

[[setup]]
name = "top"

[[setup.place]]
layout = "board"

[[setup.place]]
layout = "board"
position = [400.0, 0.0, 0.0]
```

**The step makes one layout for each group of setups that cut the same
blocks today**: setups joined by `starts_from`, setups that use the same
sheet, and setups that name the same stocks and the same models. Each
layout takes its setups' models as parts, each with its model's transform,
and their stocks; a stock that named no models is around its layout's
parts. A setup that cut fewer models than its layout has says which. Each
setup gets one place, with the way up it had. A formula on a model's
transform goes with it to the part.

What the step does where a job does not fall plainly into layouts, none of
it a guess, and no program that ran before moved by it:

- **A part says which sheet it is on.** A layout has one list of parts; a
  part a sheet arranges names the sheet (`sheet`), and says its copies and
  the turns it may be laid at (`turns`, a sheet part's `rotation` until
  now, renamed so that it is not taken for the transform's). The sheet no
  longer lists parts. So a layout may hold a sheet and a block together, as
  a setup may use both today.
- **A block around no models named, shared along `starts_from`**, was
  around each setup's own models, and where those differ the later setup
  could not run (`StartOtherBlocks`). The step names in the stock the
  models of the setup the others start from, the one that starts from fresh
  blocks: that setup's block and program are as they were, and a setup that
  was refused now starts from what it left, which is what the refusal told
  the user to write.
- **A model used as a fixture** takes its model's transform as its own, on
  the bed; in a setup that is not the default way up, turned by the setup's
  way up. The turn is put into the transform's angles, so its points may
  differ from before in the last bits of a number, and a test holds them to
  a millionth of a millimetre.
- **A model no setup, stock or fixture uses** stood somewhere and cut
  nothing. It stays a model and its transform is dropped; the step's note
  says so.
- **What was posted reads as changed, once.** The record of a posted
  program (`OutputSetup::posted`) is a fingerprint of the setup and its
  models as they are written, and they are written anew. Taking the
  fingerprint of the old shape for ever would keep the old shape alive in
  the code for nothing else. So the fingerprint is of the new shape, under
  a new name, and every program posted by a build before this one reads as
  needing to be posted again. The release notes say so.

## In the app

```
Variables
Models        a file or a box each; add, remove, replace
Layouts
  board
    block     its stock: material and shape
    bracket   a part: its position, rotation and scale
Setups
  top         its places, work zero, fixtures
    …         its operations
NC programs
```

- A model chosen is shown alone, as its file has it. A layout chosen is
  shown in its own coordinates. A setup is shown as now, with every place.
- Face up… and Face down… turn a part in its layout
  ([decision 0090](0090-a-model-may-be-one-body-of-its-file.md)), so a model
  can lie one way in one layout and another in the next.
- **Nothing more is asked of a job of one part.** Adding a model to a new
  job makes a layout holding it, a block around it and a setup with that
  layout at one place, as adding one makes a stock and a setup today.
- The word "layout" is used in the code and in two documents for a setup
  made ready to run (`Prepared`). It is given another word there, so that a
  layout is one thing.

## Stages

Each leaves `main` working and every held program as it was, on Windows and
on Linux.

1. **This record.**
2. **Layouts in the core and in the file.** Format 4 with its step, its
   tests and the defaults record; the job has models, layouts and setups
   with places. A setup with more than one place, or one moved from where
   its layout is, is refused until stage 3. `prepare`, the placed bodies,
   the sheets' arranging, the checks of a job, `starts_from`, the session's
   stage keys and the fingerprint work from them, and the command line and
   the app with them: the app shows the Layouts node, a layout's stocks and
   parts under it, and edits a part where it edited a model. The held jobs,
   written in formats 1 to 3, are read through the step and post the
   programs they posted, which proves the change. (As first written, the
   plan built layouts in memory from format 3 and changed the file two
   stages later. That needed a way to write a job with layouts back into
   format 3, work thrown away at once, so the file changes here, and once.)
3. **Several places in a setup**, the same layout more than once, and
   material carried place by place. The carried start is today one rigid
   turn of one grid; place by place it is one for each place, on grids that
   need not line up with each other. This is the hard part of the plan.
4. **The rest of the app**: a setup's places, making and copying a layout,
   putting a model into several, and what the view shows for each.
5. **Held jobs and their pictures**: the five models and two setups of the
   question, and one layout at four places, each judged by a rendered
   picture of its paths; the app's and the command line's documents,
   CHANGELOG and PROGRESS.

## As built, stage 2

The file is format 4, as sketched above, with these keys settled:

- `[[model]]` is a shape only: `name`, `path` or `box`, `body`, `units`,
  and formulas for its box and body. It has no `transform`.
- `[[layout]]` has a `name` unique in the job. Its `[[layout.part]]` has
  `model`, `transform` and its formulas, and for a part a sheet arranges
  `sheet`, `copies` and `turns`. A model is a part of a layout at most once.
  Its `[[layout.stock]]` is a stock as before, its name unique in its
  layout, its `models` naming parts of the layout, none meaning all of them.
  A sheet has no list of parts.
- `[[setup.place]]` has `layout`, `orientation` (the setup's way up until
  now) and `position`. The setup's `models` narrows what it machines, none
  meaning every part; the parts it does not machine stand as material, and
  CC225 says so, as it said of a sheet's. The setup no longer has its own
  `orientation` or stocks, and names no model outside its layout
  (`NotAPart`).
- Until stage 3 a setup has exactly one place, at position zero
  (`Places`, `PlaceMoved`); a setup with none, or naming a layout the job
  does not have, is refused (`NoLayout`, `UnknownLayout`).
- `starts_from` names a setup holding the same layout (`StartOtherLayout`).
- A model fixture has its own `transform`, on the bed in the setup's turned
  frame. Left out, the fixture stands as its file has it, whatever way up
  the setup is.

New refusals of a layout: two stocks of one name in it (`DuplicateStock`),
a model a part twice (`RepeatedPart`), a part on a sheet the layout does
not have (`UnknownSheet`), and copies or turns on a part no sheet lays
(`OffSheet`).

The record of a posted program is taken of the new shape under a new name
(`camcraft NC program setup, 2`), and so are the session's stage keys
(`camcraft stage 2`): each place's way up and position, the setup's
narrowing, and each layout's parts with their transforms, sheets, copies,
turns and whether they stand only as material, and its stocks. The stage
key [decision 0086](0086-a-run-is-kept-by-what-each-stage-is-made-from.md)
calls `layout` is `ready`, and its `ground` is made from each place and
each layout the setup holds.

**Rules that no longer have a reason and are gone:**

- *A model on two sheets*: a model may be a part of two layouts, so on two
  sheets; within one layout it is a part once (`RepeatedPart`), so on one
  sheet.
- *A sheet a setup does not use*: a setup holds its layout's sheets with
  their parts.
- *A fixture that is a part, on a sheet, or inside a stock*: a fixture
  stands at its own transform, apart from any part of the same model, so a
  model may be both a part and a fixture (a cut part holding the next). A
  fixture where a part stands is caught by the fixture clearances as any
  other is. A block is around its layout's parts, never a fixture.
- *A block shared along `starts_from` around other models*
  (`StartOtherBlocks`): a stock is its layout's, one block in every setup
  holding the layout.
- *A setup naming a stock the job does not have*: a setup names no stocks.

**A part on a sheet with a position** is still refused (`PlacedBySheet`),
not dropped: the sheet decides where it lies, and a number in a job that
does nothing is better refused than silently ignored.

**The step from format 3** groups setups by the blocks they cut: a setup
joins the one its `starts_from` names where both name the same stocks;
others that start from fresh blocks group where they name the same stocks
around the same models (a sheet's parts counted as its own). A stock no
setup uses becomes a layout of its own. **A layout is named** after its
only stock where that name is free, else after its first setup, with a
number added where the name is taken (`spare`, `spare 2`). A setup whose
models are fewer than its layout's parts says which. A setup that listed no
models could not run before; it now machines every part of its layout.
Refused with a message saying what to change: a setup naming a stock the
job does not have, and a model twice in one group's sheets.

**In the app**, as the plan says, with these choices where it changed what
was there:

- *Picking a stock by clicking it in the view is gone.* It chose which of
  the job's stocks a setup used; a setup's stocks are now its layout's, so
  there is nothing to choose. A stock is chosen in the tree.
- *A model fixture may be any of the job's models.* The list left out the
  setup's own models while a fixture could not be a part; it stands at its
  own transform now, so a part cut in one setup may hold the next. A new
  model fixture takes the transform of that model's part in the setup's
  layout, where it has one, so it is drawn where the part stands.
- *A sheet part's copies and turns are edited on both panels*, the sheet's
  (a row for each of its parts, as before) and the part's, as the same
  setting.
- A setup's panel never lets the last part it machines be taken out: an
  empty list means every part.
- The faces of a part the setup does not machine are drawn faint and are
  not picked from, as a model outside the setup was before; a pick already
  on one stays valid.

**Adding a model to a job** that already has layouts makes it a part of the
layout of the setup in hand, where its file puts it, and adds it to that
setup's narrowing if the setup narrows. A job with no layout gets one
holding it (*Layout 1*), a block around it (*Stock 1*), and the setup in
hand holds that layout if it holds none, else a new setup does.

## As built, stage 3

A setup holds one place or more, of one layout or of several, each place
any of the twenty-four ways up and at any position; `Places` and
`PlaceMoved` are gone. With one place at no position everything is laid out
as before, to the bit: every held program posts as it did on Windows and on
Linux.

- **Each place has its frame**: the layout turned its way, measured from the
  setup's work zero less the place's position. A copy of a part is laid out
  by its own place's frame (`Seat`: its place, its body, its stand, its
  frame), so a model two layouts place differently is each layout's body
  where it stands. Copies are numbered across the places, place by place,
  as a sheet numbers its own, and an operation runs along its picks copy by
  copy as on a sheet.
- **The work zero is one for the setup and lies on the bed**: the model's
  own zero is where the places' positions are measured from; a box point is
  of the box round every place's blocks or every copy machined; a picked
  point needs its model to stand once in the whole setup, so a model at two
  places refuses it (`ZeroOnCopies`, which now says how the copies come to
  stand, and `NotOnce` when laying out). Fixtures stand on the bed measured
  from the work zero; no place moves them. A position adds only where it is
  not nought, so a place at none keeps every coordinate's sign as before.
- **New refusals**: places whose blocks overlap seen from above, naming both
  (`PlacesOverlap`): the simulator's columns and the carried material are
  taken block by block, so two blocks over one spot would be one material.
  A setup's layouts' stocks are of one material (`MixedMaterials` across
  layouts). `starts_from` needs the same layouts, each as many times
  (`StartOtherLayout`, whose message now says so). `MorphOnCopies` counts
  the copies a model stands at every place.
- **The narrowing** (`models`) holds at every place; a model it names must be
  a part of one of the setup's layouts (`NotAPart`, which names them all).
- **Carried material, place by place**: one `Removed` for each earlier setup
  and each of its places, the k-th place of a layout here continuing the
  k-th place of that layout there, turned from that place's frame into this
  one's. The grid lines up with the named setup's first place only, as the
  plan proposed; the others are read between its columns, keeping material
  wherever any column had it. Measured on the two-sided plate at two places
  (`each_place_starts_from_what_was_cut_at_it`), column by column 0.5 mm
  apart against the one-place start (7,921 columns): the place lined up
  is off by more than 0.01 mm in 125 columns, the other in 184, each by
  at most 6 mm, the height of the wall there, and no column of either
  holds another count of pieces. Even the lined-up place is not exact, for
  two blocks make the simulator's grid coarser (0.049 mm against 0.033 mm
  for one): every difference is a column at a wall reading its other side.
  Not lining up costs about half as many columns again.
- **Grain**: where every place lays the stock's grain alike, it is one way,
  as before. Where places are turned so it runs different ways, walls are
  read against it block by block, each the way its own place lays it
  (CC240), and a grain finish is refused (`GrainDiffers`, CC113): no one way
  runs along it in all of them. Neither silently takes one place's grain.
- **The stage keys and the record of a posted program** already took every
  place in order, its layout, way up and position (stage 2); nothing new.
- **The picture** draws each block's box, not one box round them all.

**What the operations do across places**, measured on the hinge jig at four
places (`one_layout_at_four_places_is_cut_at_each`): 58,807.7 mm³
removed, against four times one place's 14,596.5 mm³, 0.72 % more, the
four-place grid being 0.058 mm against 0.023 mm. Each place's cutting
moves round the walls are the one place's moved by its position, to the
micrometre; how high the tool lifts between them is not, for it depends
on the material round about.
Facing was not: it faced the box round every block, as it faced several
blocks of one layout, so its passes spread evenly over all four and ran on
through the gaps between them; it was changed after this stage (below). A
boundary given as the box round the models is the box round every copy
machined, as on a sheet, and is not changed.

**In the app**, until stage 4 edits places: a job with several places
opens, is laid out, drawn, picked from and run, each copy where its place
stands it (the pick scene has a copy at each place, with its place's frame;
a pick's point is saved where the model's file has it, whichever layout's
copy was clicked). The setup's panel still sets the first place's layout
and way up only, and nothing adds, moves or removes a place. The grain is
drawn on the stock only where every place lays it alike.

## As built, after stage 3: blocks apart, the gaps, the held jobs

**Facing faces the stock, and blocks apart are faced apart.** Blocks whose
footprints, each grown by as far as the facing runs past it (its stock
offset, its padding where positive, its pass extension and the tool's
radius), meet or overlap seen from above are one group. A group is faced
as one, over the box round it and from its own top, exactly as one block
or blocks that touch were faced before; groups apart are faced one after
another, each whole before the next, the nearest next to where the last
ended, linked as an operation links separate areas, so no cutting pass
crosses a gap. A level too shallow to face is said per group top.
Measured on the hinge jig at four places 70 mm apart
(`facing_cuts_each_block_and_not_the_air_between`), the share of the
facing's cutting length over no block, sampled every 0.25 mm: before,
847.2 of 2,013.1 mm, 42.1 %, up to 12.4 mm from the nearest block; after,
334.8 of 1,497.6 mm, 22.4 %, up to 3.0 mm, against 81.3 of 374.4 mm,
21.7 %, for one block alone. What is left over air is each block's own
run-off and turns past its sides, as on any block.

**The other strategies that took the box round every block**, found by
the uses of the stock's bounds and the sweep:

- *A 2D operation given no outline* (`planar_areas`) took the box round
  the stock: it now takes the boxes round the groups, grown by nothing,
  the groups found with the cutter's radius, so a 2D pocket of the whole
  stock clears no air between blocks apart.
- *The finishes that follow the part* (parallel, scallop, contour, the 3D
  spiral, the grain finish, flat, pencil, ramp, project, Morph, spiral and
  radial: `finish_area`) took the sweep, the box round every block grown
  by the tool's reach and the margin: they now take the box round each
  group so grown. The parallel finish's lines, laid over the sweep, are
  kept inside it the same way.
- *Left as they were at first*: adaptive clearing, 3D and 2D, and pocket
  clearing read the material and cut only where it stands, so their wider
  area cost no cutting over air; but they went from block to block and
  back, and a 2D operation's top was the highest block's. Both are now
  changed (below, *Blocks apart, one after another*). Fixtures are
  measured from the stock's box as a reference, not cut.

One block, or blocks that meet, is laid out exactly as before: no held
program moved, on Windows or on Linux.

**A column outside every block holds nothing.** The simulator keeps each
column's top in single precision and kept the floor in double: a column
with nothing in it has its top at the floor, which read back up to a few
ten-millionths of a millimetre above it, so every empty column, between
blocks and wherever a cut went down to the floor, held a sliver of
material that `camcraft picture` drew as a floor between the blocks. The
floor is now kept as a top holds it, rounded once when the block is made,
so an empty column holds nothing by construction. The four-place test
asserts that none of the 760,983 columns between the blocks holds any
material, before the first cut and after the last. The readers of a
column's material (what the picture draws, whether material stands at a
height, the volume, the comparison of two runs) differed only by those
slivers, at the floor itself: no held program moved.

**The held jobs** (`crates/camcraft-session/src/golden.rs`, and the store's
edit tests), both of the public models:

- `fixtures/jobs/two-layouts.camcraft`: five models in two layouts, a
  setup each. *first* holds the hinge jig, the pocketed boss and the
  engraving plate in one block; *second* holds the plate again, turned a
  quarter round, with the dish and the cone in another. Each is faced,
  roughed with adaptive clearing and its walls cut with contour, and the
  second finished with a 3D spiral (added after stage 5, below). Every
  check passes or notes: CC206 (material left above the part where no
  tool named reaches) and CC247 (adaptive's guards).
- `fixtures/jobs/four-places.camcraft`: the hinge jig in its block at four
  places, the second a quarter turn round, faced, roughed and its walls
  cut from above, then all four turned over, each starting from what was
  cut at its own place, and the skin, the recess under the jig and the
  last of the outside cut from below, its floor finished flat (added
  after stage 5, below). Every check passes or notes: CC247.

Pictures of every setup were drawn with `camcraft picture` and looked at:
the blocks stand where the files say, the second place turned; facing
covers each block and goes between them by rapids; the roughing and walls
keep to each block, linking between them; turned over, each place starts
from what its own place left above, the quarter-turned place included,
and only the skin and the recess are cut.

## As built, after stage 5: blocks apart, one after another

**What was wrong.** Seen in the held four-place job's pictures, the rough
cleared a level of one block, went at the feed through the air to
another, and came back later: an order no one cutting four blocks wants,
and a link at depth across a gap where a clamp nobody modelled may stand.
Measured before the change, per operation, how often the tool went from
cutting one group of blocks to cutting another, and what it travelled
between (from the last cut in one to the first in the next), on the
four-place job and on a test job of the hinge jig at two places 80 mm
apart running every operation over an area
(`crossings_measured`, run by hand):

| Job, operation                 | Crossings before | At a feed before | Crossings after | At a feed after |
|--------------------------------|-----------------:|-----------------:|----------------:|----------------:|
| four places, top: face         | 3                | 179.9 mm, 12.1 s | 3               | 179.9 mm, 12.1 s |
| four places, top: rough        | 37               | 1,916.3 mm, 77.6 s | 3             | 12.0 mm, 1.4 s  |
| four places, top: walls        | 48               | 280.2 mm, 27.4 s | 3               | 17.5 mm, 1.7 s  |
| four places, bottom: face      | 3                | 237.2 mm, 15.9 s | 3               | 237.2 mm, 15.9 s |
| four places, bottom: rough     | 18               | 1,025.9 mm, 42.0 s | 3             | 12.0 mm, 1.4 s  |
| four places, bottom: walls     | 6                | 35.0 mm, 3.4 s   | 3               | 17.5 mm, 1.7 s  |
| two places: adaptive           | 13               | 728.7 mm, 30.4 s | 1               | 4.0 mm, 0.5 s   |
| two places: pocket clearing    | 15               | 161.9 mm, 13.7 s | 1               | 4.0 mm, 0.5 s   |
| two places: 2D adaptive        | 4                | 679.1 mm, 46.1 s | 1               | 102.9 mm, 7.0 s |
| two places: contour            | 12               | 70.0 mm, 6.6 s   | 1               | 5.8 mm, 0.6 s   |
| two places: scallop            | 29               | 169.3 mm, 16.1 s | 1               | 5.8 mm, 0.6 s   |

The 2D pocket, the 2D contour, parallel, the 3D spiral, flat, ramp and
pencil crossed once before and once after. "At a feed" counts every move
at a feed between the two cuts, the leads, ramps and descents beside
each block included; after the change none of it is over a gap: farther
than a 6 mm tool's radius from every block, the only moves at a feed are
adaptive's descents to its first level beside the next block, 2 mm a
crossing, and facing's run-off, 0.4 mm in all, and every other move over
a gap is a rapid at the clearance height, 10 mm over the highest block.
The 2D adaptive's 102.9 mm is its ramp down beside the second block, over
the block's edge, not over the gap.

**What was built.** A group is what facing's groups are, blocks that meet
seen from above once each is grown by the tool's reach past it (its
diameter, the stock it leaves, the boundary's margin and the
tolerance), so
copies on one sheet, one block, are one group and blocks that touch are
one too.

- *The order.* Every operation over an area, the clearings, the 2D
  operations and the finishes that follow the part, puts each pass with
  the group nearest its start and orders the groups' passes group by
  group (`path::ordering::by_groups`): the first pass's group first, then
  the group nearest where the last one ended, each put in order within
  itself as before. Drilling, boring, circular, threads, slots, traces,
  the 2D chamfer and engraving keep their own order: what they cut is a
  feature, not an area.
- *Adaptive clearing* cannot be put in order afterwards, as its links
  stay down inside a pass; it now clears each group on its own, over the
  box round it grown by the tool's reach and from that group's top, the
  nearest next, and its report sums the groups'. 2D adaptive does the
  same with the areas over each group.
- *Between groups* the linker treats the boxes round the groups as
  separate parts (decision 0006's `BetweenParts`): a way from one to
  another never stays down, it goes up to the clearance height and across
  by a rapid.
- *A 2D operation's top* over blocks apart of different heights is each
  group's own top: its areas are cut per group, each from that group's
  top, so nothing is cut above the lower block. With an outline, the
  outline is cut over each group it reaches. Tested with two layouts in
  one setup, one block 5 mm taller than the other
  (`a_2d_operation_cuts_each_block_from_its_own_top`): no cut over the
  lower block is above its top, and the taller is cut from its own.

The test `each_operation_cuts_blocks_apart_one_after_another` holds every
operation of both jobs to groups − 1 crossings. One group is cut exactly
as before: the eleven older held jobs, the sheet's copies among them,
post the same programs on Windows and on Linux. The four-place job's
programs moved, and were recorded anew with its finish (below).

**Pictures**, drawn with `camcraft picture`, from above, after the rough:
on all four blocks, above and below, the rough's links keep to each
block and the only lines across the gaps are rapids, four blocks one
after another. Inside each recess below there are short rapids along the
recess's edge where adaptive lifts between passes in the narrow recess;
that is adaptive's own and not changed here.

**The held jobs finished.** Neither held job ran a 3D finish over blocks
apart, so nothing but unit tests held the finishes' keeping to each group.

- *four-places*: from below, the rough now leaves 0.2 mm on the floors
  and a flat finish with the 6 mm cutter takes the recess's floor down to
  size, block by block; it removes 222 mm³ over the four. With it
  CC206 notes nothing: the strip less than a millimetre wide that was
  left along the recess at each place (6.7 mm² in all, up to 9.44 mm
  high) is cut by the finish's passes round the floor. A flat finish
  from above was tried first and taken out: from above the jig's only
  flat faces are its tops, which facing cuts, and it removed nothing.
- *two-layouts*: the second setup ends with a 3D spiral with a 4 mm ball
  (stepover 0.8 mm) over its block, the dish's slopes and the cone and
  the 0.2 mm the rough leaves on the plate's floors; 10.6 minutes asked.
  What CC206 still notes, place by place (`leftover_listed`, run by
  hand), is only what the tools named cannot reach. First setup, 178.5
  mm² in 9 places: the plate's L, 4 mm wide and 3 mm deep, which no 6 mm
  cutter enters (155.1 mm², up to 3.2 mm, the rough's 0.2 mm on top of
  the 3 mm); the triangle's three corners (10.1, 3.9 and 3.8 mm²) and
  the rectangle's four (1.4 to 1.5 mm² each), sharp corners a 3 mm
  radius leaves; and one cell within the L's box, 0.02 mm². Second setup, 161.9
  mm² in 27 places: the same L (140.5 mm², up to 3.0 mm) and corners,
  turned, which the 4 mm ball cannot enter either, and 0.6 mm² along the
  foot of the dish's steep inner wall, up to 1.5 mm, seen in the plan
  picture as a thin line there: most likely where the wall meets the
  floor in a tighter round than the ball's 2 mm radius (the dish's own
  round there was not measured). The dish's slopes
  and the cone have nothing over the limit. The L-shaped band in the
  second setup's plan picture is that L.

## As built, stage 4: the app

- **A setup's places** are cards on its Position tab, one a place: its
  layout, which face is up and which quarter turn (the control the setup
  had), its position on the bed, Duplicate and Remove, the last never
  removed. Add place and Duplicate stand the copy 10 mm clear of the
  rightmost block along X, rounded up to a whole millimetre, and put it
  last. Places whose blocks overlap flag the tab, with the core's message
  under the cards and a line in the view saying why nothing is drawn; a
  start refused for other layouts or counts is said under *Starts from*; a
  work zero or a Morph picked on a model standing at two places is said at
  the work zero and on the operation. What a setup machines it machines at
  every place, and the Parts tab says so.
- **A place's position is a number, not a formula.** The core's table of a
  setup's formulas covers its work zero only, and the app was built
  without changing the core. Adding a place's position to that table is
  left for later (*Not done*).
- **Layouts** are made (a layout with one stock), duplicated (its stocks
  and parts with their transforms, under a free name) and removed from the
  tree and the layout's panel. Removing one takes its places out of the
  setups that hold it, and is refused, with the reason, where a setup
  holds no other layout: a setup is never left with no place.
- **A model in several layouts.** Add part, on a layout, makes a part of a
  model already in the job without reading its file again; Take out of
  layout, on a part, leaves the model in the job. A model's panel names the
  layouts that hold it, and removing a model names the layouts that lose a
  part.
- **The view shows what is chosen**: a model alone at its file's own zero;
  a layout, or one of its stocks or parts, alone in the layout's own
  coordinates, without the Setup, Playback and Analyze bar; a setup with
  every place. Picking builds its scene from what is shown.
- **The view fits what it shows by the width and the height of the view
  both.** It fitted by height only, which cut a layout shown alone, or a
  row of places, off at the sides in a view taller than it is wide. A
  setup keeps the camera it had when last left, and is not fitted again
  for what changed while another thing was shown. (Since
  [decision 0093](0093-what-is-shown.md), stage 1: it is fitted again
  where what it shows changed meanwhile, and a layout or a model keeps its
  camera too.)
- **Adding a model while a setup is in hand** puts it into the layout of
  the setup's first place, the one the setup is drawn from first; with a
  layout, a stock or a part chosen, into that layout. A model fixture's
  transform, where it is first made one, comes from the first layout, in
  the order of the places, that holds the model.
- The picture of a sheet played back waited 300 s for the material and
  failed on a busy machine, the material being swept on one thread at
  about a third of the speed of the run; it waits eight times the run's
  time, and 300 s at least. Not a fault of the app.

## Not done

- **A place's position from a formula**: a setup's formulas cover its work
  zero only.
- **An NC program that repeats a setup at several work offsets**, for
  blocks that cannot be set down a known distance apart and are each
  touched off. The owner wants it, later; it is an NC program's setting and
  changes nothing here.
- A model placed by hand more than once in one layout, and a part pinned by
  hand on a sheet that arranges the rest.
- A path worked out once for a layout and repeated at each of its places.
- A place at an angle that is not one of the twenty-four.
