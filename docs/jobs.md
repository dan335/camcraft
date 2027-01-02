# Jobs, checks and the command line

## A job file

A job (`.camcraft`, TOML) has three groups, and its machines with their programs.
`examples/rail-jig.camcraft` is the reference job.

- **Models**: shapes, each a design file, a box or another shape the job
  makes, and nothing more: where
  one stands is its layouts' to say. A file is referenced by path relative
  to the job file (with `/` between folders on every system), never copied
  in. A STEP file states its own units; an STL needs `units = "mm"` or
  `"inch"`. A model may be a box the job describes in place of a file: `box =
  [300.0, 150.0, 25.0]`, its size along X, Y and Z in millimetres, each above
  zero, its corner of least X, Y and Z at the origin.
  It has no `path` and no `units`; a model has a file or is a box, never both
  and never neither. A box is loaded, picked from and cut as a model read
  from a file is: a board to flatten or cut to size needs no drawing.
  A model may also be one of six other shapes the job makes, written as
  `shape`, with its `kind` and its sizes in millimetres:
  - `{ kind = "cylinder", diameter = 40.0, height = 20.0 }`, a round post;
  - `{ kind = "tube", outer = 40.0, inner = 30.0, height = 20.0 }`, a round
    post with a round hole down its middle, `inner` less than `outer`;
  - `{ kind = "cone", bottom = 40.0, top = 10.0, height = 30.0 }`, a round
    post that narrows upwards. A `top` of 0 makes a point. The top may not be
    wider than the bottom: a tool coming down from above could not cut under
    it. To get that shape, turn the cone over with the model's `rotation`;
  - `{ kind = "sphere", diameter = 50.0 }`, a ball;
  - `{ kind = "dome", diameter = 50.0 }`, half a ball on its flat side;
  - `{ kind = "wedge", length = 60.0, width = 30.0, height = 20.0 }`, a block
    `length` along X and `width` along Y, whose top slopes from `height` at
    X 0 down to nothing at its far end.

  Every size is more than zero, but a cone's `top` may be 0. A round shape
  stands on Z 0 with its middle on the Z axis, so a turn of the model keeps
  it in the middle. A wedge stands as a box does, its corner of least X, Y
  and Z at the origin. Each size may be a formula, at `shape.diameter`,
  `shape.height` and so on. A shape's faces are exact, as a STEP file's are:
  its round faces are true cylinders, cones and spheres, meshed to the job's
  tolerance. So a cylinder's side can be picked for the Round operation as a
  STEP file's can. A cone's side is refused there as a tapered wall, and a
  sphere's as not a round wall, as the same faces from a STEP file are. A
  model is a file, a box or a shape, and only one of them. One that is two
  of them, or none, is refused with its name, and so is a shape with `units`
  or `body`.
  A STEP file may hold several bodies, the parts of a thing drawn together.
  `body = 3` makes the model the third of them alone, counted from 1 in the
  file's order (the order of their numbers in the file), each where the file
  puts it; its faces are numbered within it, from 0, so its picks name its
  own faces. Without `body` the model is the whole file. A file that has no
  body 3 is not loaded, and says so: "*file* holds 2 bodies, so it has no
  body 3", as a missing file is not loaded (a load error, the report's
  `error`, not a check: a job whose models cannot be loaded is never run). A
  box or an STL has no bodies, and a job file naming one for it is refused,
  as is `body = 0`. The whole file is read and checked against what it says
  of itself as ever, and the part kept is its body's faces alone, so a part
  is exactly its piece of the whole file, face for face. Added in 0.21.0,
  in format 3: 0.20.0 and the builds before it do not read a job that names
  a body. Its name in the file
  is shown in the app wherever its parts are listed; the job keys a part by
  its number, which the file's order keeps, not by that name, which a file
  need not give nor keep apart.
  A model may say how its file is to be read beyond its units, for a file
  drawn the wrong way up or at the wrong size. `rotation = [90.0, 0.0, 0.0]`
  turns it in degrees about X, then Y, then Z. The turn is about the file's
  origin. `scale = 2.0` makes it larger by that much, the same every way.
  A scale must be more than zero, so a model is never mirrored. Both come
  after its units and before any layout places it. Both may be formulas, as
  `box` may. Left out, the model is read as drawn, and a job that leaves
  them out is written as before. Rotation and scale set here apply in every
  layout that uses this model. Everything after loading sees the model
  turned, as if its file had been drawn so: its layouts, sheets, stocks,
  setups and fixtures. A pick's point stays in the file's own coordinates,
  so picks follow the turn
  ([decision 0099](decisions/0099-how-a-model-reads-its-file.md)). Added in
  0.24.0: 0.23.0 and the builds before it do not read a job that turns or
  scales a model.
  A model may also say which point of it is its **origin**, the point a
  layout's position places and its rotation turns about. Left out, the
  origin is where its file has it, as before. `origin = { kind =
  "box-point", x = "min", y = "min", z = "min" }` puts it at a point of the
  model's own box, after its rotation and scale: `min`, `center` or `max`
  along each of X, Y and Z, so `min` on all three is its front-left bottom
  corner. It stays at that point when the model is turned or scaled, or its
  file changes. `origin = { kind = "point", snap = "vertex", index = 12, at
  = [10.0, 0.0, 5.0] }` puts it at a point picked on the model, a corner
  (`snap = "vertex"`), where `at` is the point in the file's own
  coordinates, as every pick's is, so it follows the model's turn; `index`
  is the corner's number when it was picked. The model is moved so that
  point is at 0, 0, 0, after its rotation and scale and before any layout
  places it. Picks on the model stay where they are on it. A point whose
  `at` is not a number is refused, and so is splitting a model whose origin
  is on its box, as each part would find it on a box of its own. Added after
  0.24.0, in the same format: a job that leaves it out means what it did,
  and the builds before it do not read a job that sets it
  ([decision 0117](decisions/0117-a-models-origin.md)).
- **Layouts** ([decision 0091](decisions/0091-layouts.md)): stock and the
  models laid out in it, each named, the name its own in the job.
  - Its **models**, each a model laid in the layout, are its
    `[[layout.part]]` tables, each by
    `model` and its `transform`, a position, rotation and scale: `position`
    where the model's origin goes (its file's, unless the model sets its
    own `origin`), `rotation` in degrees about the layout's X, then Y, then
    Z, about that origin, and `scale` along the model's X, Y and
    Z, more than zero (never mirrored), for example `transform = { position =
    [60.0, 5.0, 0.0], rotation = [0.0, 0.0, 30.0], scale = [1.5, 1.5, 1.5]
    }`. They are added to the model's own rotation and scale, where it has
    them, in this layout only. Everything past loading sees the model where
    it is placed; a pick's point stays where the file has it, so picks move
    with their model. A model may be laid in a layout any number of times,
    each its own `[[layout.part]]` with its own transform, and in several
    layouts, placed differently in each
    ([decision 0114](decisions/0114-a-model-in-a-layout-more-than-once.md)).
    Whatever names the model (a stock's `models`, a setup's `models`, a
    pick, a work zero picked on it) names every time it is laid, and a face
    picked once is cut on each. A model a sheet arranges is laid in its
    layout once: the sheet lays as many copies as its part asks for.
    A model laid off a sheet may repeat in a row or a grid: `repeat = { across =
    3, down = 2, gap = 10.0 }`, its copies along X, its rows along Y (each 1
    or more, at most 1000 copies in all) and the space between one copy and
    the next, in mm (0 or more; 10 left out, whatever the job's unit; the
    app starts it at 0.5 in in a job in inches). The first copy stands where
    its transform puts it; each next is the model's size as it stands
    plus the gap further along X, and each next row as far along Y. Left out
    it is one copy, and a job file writes nothing. Its numbers may be
    formulas (`repeat.across`, `repeat.down`, `repeat.gap`). A stock around
    the models is around every copy, every copy is cut, each operation over
    all of them before the next, and a work zero picked on the model is
    refused, as on a sheet's copies. `repeat` on a model a sheet arranges is
    refused: the sheet lays its own copies.
  - Its **stocks** (`[[layout.stock]]`) are blocks of stock in the
    layout's coordinates, each named, the name its own in the layout: around
    models (those its `models` names, or every model of the layout when none
    are named) with margins, a fixed box, or a sheet that arranges models on
    itself (below). A fixed box has a size and, on each axis, a place against
    the same models: centred, offset from the low or high side, or at a
    coordinate. So it follows the models when they move. A top and a bottom
    setup holding the same layout share its blocks and see them from each
    side.
- **Setups**, in the order they are machined: the layouts each holds, each
  at a place on the bed (`[[setup.place]]`, below), what of them it
  machines, work zero (the
  model's, a point on the stock or model box, or a point picked on a model,
  plus an offset), and its operations. Everything past making it ready
  (`camcraft_engine::setup::prepare`) is in the setup's own frame, so strategies,
  linker, simulator and post never see a rotation. With the default
  orientation and work zero, a run is bit-identical to before setups
  existed. A setup can be cut on
  any machine: what is a particular machine's is said on that machine. A setup
  starts from fresh blocks of its stocks, or from what another setup left of
  them (`starts_from`, [below](#where-a-setups-stock-starts)), and may
  list the clamps and vises standing on the table while it is cut
  ([Fixtures](#fixtures)).
- **Machines** (`[[machine]]`, [Machines and programs](#machines-and-programs)):
  each machine the job is cut on, whose post its programs are written with, and
  under each its programs, one for each setup it cuts: the work offset the setup
  is cut at there, the folder its files go into and how they are named, and the
  operations it does.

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
orientation = { z = "+z", x = "+x" }
```

**What a setup holds** is said by its places (`[[setup.place]]`), one or
more. Each names `layout`, the layout it stands, and `orientation`, which
way up the layout is there, one of the 24 square ways a part sits (the
default, `+z` up and `+x` along X, when left out), and `position`, in
millimetres, where on the bed it stands the layout turned that way: X, Y
and Z from where it would stand at none (`[0.0, 0.0, 0.0]`, the default).
A setup may hold different layouts, or one layout at several places, each
its own way up: a board cut four at a time is one layout at four places.

```toml
[[setup]]
name = "four up"

[[setup.place]]
layout = "board"

[[setup.place]]
layout = "board"
position = [150.0, 0.0, 0.0]

[[setup.place]]
layout = "board"
position = [0.0, 120.0, 0.0]
orientation = { z = "+z", x = "+y" }
```

A setup with no place, a place naming a layout the job does not have, or a
position out of range is refused, and so is a setup's `models`, or a
stock's, naming a model that is not in its layouts. Laid out, two
places whose blocks overlap seen from above are refused, naming both: move
one by its position until they are clear. So are two of a layout's models
laid from one model where the boxes round them overlap seen from above, as
the place has the layout, named as the app names them (`'bowl'` and
`'bowl (2)'`): each is cut where the other stands, so move one clear. A
work zero picked on a model laid more than once is refused, as one on a
model at several places is: the pick is no one place. Every stock of every layout a setup holds is one material.
A setup machines every model of the layouts it holds, at every place, unless
its `models` narrows it, `models = ["bracket"]`, naming models of its
layouts: the narrowing holds at every place. The models it does not machine
stand in the stock, neither machined nor checked, and CC225 says so.

**The work zero is one for the setup**, whatever its places. From the
model's own zero (`model-origin`) it is the point the places' positions
are measured from: with one place at no position, it is the layout's own
zero turned with it, as it always was. At a point of the stock's or the
models' box (`box-point`) it is that point of the box round every place's
blocks, or round every copy machined. Picked on a model, it needs the
model to stand once in the whole setup: a model at two places, or laid
twice by a sheet, stands more than once, and the pick is refused (put it
on the stock). Fixtures stand on the bed where they say, measured from the
work zero, and no place moves them. A setup whose `origin` is left out has
the model's own zero; a setup made in the app is written with the stock's
front-left corner on its bottom, `{ kind = "box-point", of = "stock", x =
"min", y = "min", z = "min" }`, the tool touched off on the bed.

Operations work on every place at once, as they do on a sheet's copies: a
pick on a model is on every copy of it at every place, an operation runs
along its picks copy by copy, place by place, and a Morph picked on a model
that stands at two places is refused, as on a sheet. Where the places stand
the stock's grain different ways, as places turned differently do, walls
are read against the grain block by block, each the way its own place lays
it (CC240), and a grain finish is refused (CC113): no one way runs along
the grain in all of them.

Blocks apart are machined apart. A group is blocks that meet seen from
above once each is grown by as far as the operation's tool reaches past
it (for facing, as far as the facing runs past it). Every operation that
works over an area, the clearings, the 2D operations and the finishes
that follow the part, cuts one group whole before the next, the nearest
next, and goes between them by a rapid at the clearance height: no pass
and no link at a feed crosses the gap between two groups. Facing faces
each group over the box round it and from its own top. Adaptive clearing,
3D and 2D, clears each group on its own, from that group's top. A 2D
operation given no outline works over the boxes round the groups, and a
2D operation's areas over a group start from that group's top, so with
blocks of different heights nothing is cut above the lower one. The
finishes that follow the part (parallel, scallop, contour, the 3D spiral
and the rest) keep to the box round each group grown by the tool's
reach. Copies on one sheet are one block, one group, and are cut as they
always were, as are blocks that meet, or one block.

Turned over, a setup holds the same layouts as the setup it starts from,
each as many times, and each place starts from what was cut at the same
place of the same layout there, the first from the first. Four up, cut on
top, then turned over where they stood
(`fixtures/jobs/four-places.camcraft` in full, with
`fixtures/jobs/two-layouts.camcraft` for two layouts in two setups):

```toml
[[setup]]
name = "top"

[[setup.place]]
layout = "jig"

[[setup.place]]
layout = "jig"
position = [70.0, 0.0, 0.0]
orientation = { z = "+z", x = "+y" }

# ... two more places, and the operations

[[setup]]
name = "bottom"
starts_from = "top"

[[setup.place]]
layout = "jig"
orientation = { z = "-z", x = "+x" }

[[setup.place]]
layout = "jig"
position = [70.0, 0.0, 0.0]
orientation = { z = "-z", x = "+y" }

# ... the same two more, turned over
```

Format 4 ([decision 0091](decisions/0091-layouts.md)), read from 0.22.0:
until then a model had its `transform`, a job its stocks, and a setup listed
its models and stocks and its own `orientation`. A job of format 3 or before
is read as format 4 by one step that keeps every program as it was: setups
that cut the same blocks (joined by `starts_from`, or naming the same stocks
around the same models) become one layout, named after its only stock, else
after its first setup, numbered where the name is taken; each model is
laid in it with its transform; a setup that cut fewer models than its layout has
says which. A model no setup, stock or fixture uses loses its transform,
and the note on reading says where it stood. A job the step cannot read
faithfully is refused, saying what to change. Builds before 0.22.0 do not
read format 4.

A job may also have **variables** (`[variables]`, [Variables](#variables)),
names given numbers or formulas that any of its settings' formulas read, and a
**unit** (`unit = "inch"`; millimetres when left out) in which a formula's
numbers without a unit are read ([Expressions](#expressions)), and in which
what the app makes starts at round values
([What new things start at in inches](#what-new-things-start-at-in-inches)).

**An arranged sheet** (`kind = "arranged"`,
[decision 0031](decisions/0031-arranged-sheets.md)) is a sheet of a fixed size
where it is, which lays its models out on itself: where each copy of each model
stands is worked out from their shapes and the sheet's settings, again whenever
a model, the sheet or a setting changes, and is never written in the file.
`examples/sheet.camcraft` is one. Its settings:

- `size`, its length along X, width along Y and thickness, each more than zero.
  It has no default: a sheet is the size it is bought at.
- `corner`, its front-left bottom corner in the layout's coordinates, wherever
  its models are; the origin when left out.
- `spacing` (10 mm), the least gap between two models seen from above, and
  `border` (10 mm), the least gap between a model and the sheet's edge. Neither
  may be below zero, and twice the border must be less than the sheet's length
  and its width. Leave at least the cutter's width between models to cut out
  between them.
- `rotation`, the turns about Z a model may be laid at: `"none"`, `"half-turn"`,
  `"quarter-turns"` (the default), or `{ step = 15.0 }`, every whole number of a
  step of 1 to 180 degrees.
- `from`, the corner packing starts from, seen from above, the front towards −Y
  and the left towards −X: `"front-left"` (the default), `"front-right"`,
  `"back-left"` or `"back-right"`.
- `along`, the axis the sheet is used up along, `"x"` (the default) or `"y"`:
  models fill across it first, so what is left over is whole at the far end.
- `seat`, the face the models stand on: `"bottom"` (the default) stands each by
  its lowest point on the sheet's bottom face, to be cut out of the sheet;
  `"top"` puts its highest point at the sheet's top.

A sheet has no list of models: it lays the models of its layout that name it,
in the layout's order. Such a model (`[[layout.part]]`) says `sheet`, the
sheet's name, with `copies` (1, up to 1000) and `turns`, the model's grain,
used instead of the sheet's `rotation` (`"none"` or `"half-turn"` keeps it
running the way the model is drawn). Until format 4 the sheet listed its
models, and a model's turns were its `rotation`.

A model on a sheet keeps its own rotation and scale, which say which way up it
stands; its outline seen from above, holes and all, is what is laid. Its
position must be zero: the sheet places it, and a position given is refused
rather than ignored. Each copy is the model turned about
Z and moved, and seated by the seat. Models are never nearer each other than the
spacing, nor the edge than the border, and may stand up to a quarter of the
spacing further apart; a smaller model can stand in a larger one's hole. A copy
there is no room for is left out, and CC109 fails until it fits; the rest are
placed and cut. One sheet lays out its own models only: nothing goes on to a
second sheet, and no model can be placed by hand.

**What a stock is made of** ([decision 0061](decisions/0061-what-the-stock-is-made-of.md))
is said by its optional `material`, which moves no path and no program: it is
what the chips are held to ([below](#the-chip-each-tooth-takes)), in the app
on every run and on the command line with `--chips`. Left out, the chips are
held to hardwood's chart and the run says it assumed so.

```toml
[[layout.stock]]
name = "block"
kind = "around-models"
material = { kind = "hardwood", species = "hard-maple", grain = "x" }
```

- `kind`: `"softwood"`, `"hardwood"`, `"plywood"`, `"mdf"` (and
  particleboard), `"hard-plastic"` (acrylic, polycarbonate),
  `"soft-plastic"` (HDPE, UHMW), `"steel"`, `"aluminium"` (wrought: plate
  and bar) or `"brass"`. It chooses the chart of the chips a tool wants;
  soft plastics have none, so their chips are not measured. A metal's
  figures are its own ([decision 0083](decisions/0083-metals.md)), for the
  tool's `material` (carbide where the tool does not say).
- `grade`, a steel's only, as bought: `"mild"` (low-carbon, free-machining
  with it), `"alloy-annealed"` (medium-carbon and low-alloy),
  `"alloy-pre-hardened"` (about 28–32 HRC) or `"tool-annealed"`. Left out, a
  steel is taken as mild, and what reads it says so. Written only where
  given.
- `species`, a wood of the stock's kind from a short list, whose density
  follows (the *Wood Handbook*'s specific gravity at 12% moisture, with the
  water it holds): hardwoods `"ash"` (672 kg/m³), `"basswood"` (414),
  `"beech"` (717), `"birch"` (694), `"cherry"` (560), `"hickory"` (806),
  `"hard-maple"` (706), `"soft-maple"` (605), `"red-oak"` (706),
  `"white-oak"` (762), `"poplar"` (470), `"walnut"` (616); softwoods
  `"cedar"` (358), `"douglas-fir"` (538), `"white-pine"` (392),
  `"ponderosa-pine"` (448), `"yellow-pine"` (571). Or
- `density`, in kg/m³, 50 to 2000, for a wood not on the list or a board; not
  with a species. Nothing reads the density: power and force are worked out
  only in a metal ([What cutting a metal asks](#what-cutting-a-metal-asks)),
  and a metal takes no density.
- `grain`, which way the fibres run along the stock's top, seen from above:
  `"x"`, `"y"`, or an angle in degrees from X towards Y. Then the checks
  note walls cut against it (CC240), and a finish may be fed slower where
  it cuts against it and its walls cut corners first and start on long
  grain (`passes.use_grain`).

A metal takes no `species`, `density` or `grain`. A layout's stocks must all
say the same material, of the same grade.

```toml
material = { kind = "steel", grade = "alloy-pre-hardened" }
```

**In a metal**, what the app makes starts as the metal wants
([decision 0083](decisions/0083-metals.md), stage 5). These are what the app
writes into the job when it makes the thing, so the file says them; what a
file leaves out means what it always did, whatever its stock:

- a new operation enters by helix where its strategy offers one, else by
  ramp, at a ramp angle no steeper than the metal's (3° in steel, 10° in
  aluminium and brass; the default 2° is already under both); roughing
  (adaptive and 2D adaptive, pocket clearing, a 2D pocket) leaves 0.2 mm each
  way, unless its tool's preset says otherwise; on a machine with
  `rough_conventional = true` an operation that clears cuts conventional
  (adaptive and 2D adaptive, pocket clearing, a 2D pocket, facing); a finish is
  made as in wood;
- a new job made with a metal stock, or a job with no operations whose stock
  is made a metal, takes a tolerance of 0.01 mm, unless it is finer already.

Stock left (CC206) is counted in a metal from two simulation cells or
0.1 mm, whichever is more, rather than wood's 1 mm.

```toml
[[layout]]
name = "sheet"

[[layout.part]]
model = "bracket"
sheet = "sheet"
copies = 6

[[layout.part]]
model = "side"
sheet = "sheet"
turns = "half-turn"

[[layout.stock]]
name = "sheet"
kind = "arranged"
size = [2440.0, 1220.0, 18.0]
spacing = 12.0
rotation = { step = 15.0 }
```

A setup holding the layout machines the models it machines, every copy of
each; the sheet's other models stand on it as stock, neither machined nor
checked (CC225). A pick on such a model is on every copy, so one pick cuts
them all, and an operation runs along its picks copy by copy, each copy's in
the order picked; picks only on a model with no copy placed say so. The job
refuses a sheet the layout does not have, copies or turns on a model no sheet
lays, copies outside 1 to 1000, a size not more than zero, a spacing or
border below zero, a border that leaves no room, a step outside 1 to 180
degrees, a position on a model a sheet places, a work zero picked on a model
its setup stands more than once, laid twice by its sheet or standing at two
places (the pick is on every copy, so it is no one place: put it on the
stock), and a Morph whose curves are picked on one (Morph cannot yet morph
across copies). A model may be laid on sheets of two layouts, each laying it
its own way.

An operation has a strategy (parallel, scallop, 3D spiral, contour, ramp, pencil, project, morph, flat, spiral,
radial or morphed spiral finishing, adaptive clearing, pocket clearing, a 2D profile, a 2D
pocket, 2D adaptive clearing, facing, slot, trace, a 2D chamfer, engrave, bore,
circular, thread or drilling, or the grain finish), a tool, heights, passes and
linking. Every one of them is read, run and posted alike, but only adaptive
clearing, the 3D spiral, the grain finish, contour and facing have been reviewed so far; the others are being gone over one at a time, and
until then they are *untested*: the app offers them under its Untested group
and marks them so ([the app](app.md)), and `camcraft post --strategy` marks them
in its help. Scallop (`"scallop"`) cuts passes a stepover apart
along the surface, offset in from the boundary, so the cusp is the same on a
slope as on the flat
([decision 0009](decisions/0009-scallop-distance-field.md)). That surface is
where the tool's tip can be, walls included, and below the line where the
tool leaves the part from above, as down a part's upright or tucked-in
outside, it goes straight down beside the part to the Bottom, where it is
cut ([decision 0050](decisions/0050-the-tool-surface-from-exact-crossings.md)).
Its passes cut every slope, walls included, a stepover apart along the
surface down them, and go on down the flank beside the part as rings of the
same field to the Bottom
([decision 0035](decisions/0035-scallop-over-every-slope.md),
[0037](decisions/0037-scallop-to-where-the-tool-leaves-the-part.md)). A
point on gentle ground is dropped onto the part; one on steep ground, a wall
or the flank, is found by a level move at its own height. Where the rings
meet the line where the tool leaves the part at a slant, as round a bowl
that bulges lower on some sides than others, the ground between the last
ring that goes all the way round and the line is filled with closed rings
that turn gradually from the one into the other, rather than being cut into
arcs by it: inside out from an inner edge, where the line is closed and the
band between a ring no wider than twice the tool's diameter
([decision 0038](decisions/0038-scallop-rings-blend-into-an-edge-at-a-slant.md)).
Where a ring starts a step under the last, down a steep wall, the tool goes
down onto it along it at the linking's default ramp angle, above it. Outside
in, round a part that stands up out of the Bottom, the rings wholly down the
flank beside it are cut first, from the top down, the last of them where the
surface is cut at the Bottom, a level ring; the rings over the part follow
from there.
Where the tool rolls over a sharp convex edge along a strip that runs right
round, ground either side, as over the edges of a bowl's flat rim, the rings
stop where the tool starts rolling over it and start again where it has
rolled over, each of those lines a ring. Inside out, rings up to it blend
into it as into the line where the tool leaves the part, and the ground past
it is ringed out from its far side; outside in, the ground past it is ringed
in from its near side and blends into the one closed edge inside it, where
it has one, as the floor's edge of a bowl whose floor is avoided. So no ring
climbs over the edge and back
([decision 0039](decisions/0039-scallop-zones-at-a-sharp-rim.md)). Where
the rings of the ground either side cannot all close so, a band into an edge
being too wide to blend, as round a pocket off centre in a block, the edges
are crossed as before; so is an edge that runs off the area, or one beside a
wall too narrow seen from above.
Where rings in from an edge would come to points, as at the ends of an oval
floor with nothing avoided, the last ring going in with no corner is kept
and inside it the rings go round a spine, a line midway between its two
sides, and blend into it: inside out from the spine out, outside in in to
it, the spine last
([decision 0040](decisions/0040-scallop-spine-inside-the-last-smooth-ring.md)).
Up an
upright wall above a face avoided, as a pocket's above its floor, the rings
run up the wall from its foot. It cuts
`direction = "climb"` unless `"conventional"` or `"both-ways"`
([decision 0096](decisions/0096-scallop-climbs-unless-asked.md)). Climbing,
each ring goes the way that makes the surface it leaves on the tool's
right, with a clockwise spindle, as the grain's figures read it: on a
slope the slope's side, so round a hollow anticlockwise and round a boss
clockwise, from the boundary in or from the middle out alike; nearly
level, where the ball touches within half a stepover of its axis (under
8° for a 6 mm ball at 0.8 mm), the side still to finish. A ring that runs
along a hollow's wall and round a boss's foot goes the way most of it
climbs; where it runs over a top the stock leaves bare, cutting nothing,
it goes the way the rim it dips over asks. The checks (CC244) read the
surface each ring makes, level ground as both, so they may note the
innermost rings on a hollow's floor, which make nearly all their surface
on both sides and the rest by the slope, and from the middle out the
first rings round a summit, which make the cap inside them. An open
pass is cut the way asked, the tool going back to its start. Both ways cuts
each ring toward the side still to finish and each open pass from its
nearer end, for fewer links; a file of format 4 or before that leaves the
direction out cuts both ways, as it always did. `order = "outside-in"` unless
`"inside-out"`, and only where the surface is between `slope_from` and
`slope_to` degrees from level (0 and 90). The edge of a face avoided is an edge
of its rings, as the boundary is: they are laid round what is avoided, a pass
along its edge. Inside out, where the ground has inner edges (a hole in the
area, or the edge of a face avoided), the rings are measured out from them,
the first along the edge. Each closed ring starts on
one straight seam out from where the first started. Its stepover starts as
parallel's.
The 3D spiral (`"3d-spiral"`) cuts one continuous spiral over the same
surface, with no link between its turns
([decision 0051](decisions/0051-one-spiral-that-follows-the-edges.md)). Its
turns follow the surface's own edges where they are near them, the edge of
the area where it is cut at the Bottom and the two borders of a flat between
two strips where the tool rolls over a sharp edge, as a bowl's flat rim, and
change shape gradually between; round the middle of a floor they are smooth
ovals. `passes.stepover` is a maximum: no two neighbouring turns are farther
apart along the surface, and where two edges come closer than elsewhere the
turns close up, so the path is longer than one at a constant stepover. It
starts once round an oval in the middle and ends once round along the edge
of the area at the Bottom, unless `order = "outside-in"`, which cuts the same
spiral from the edge in. It goes round one way: `direction = "climb"`, as it
starts, cuts a wall round a hollow climbing and so a wall round a boss
conventional, and `"conventional"` the other way, which round is which way
seen from above hanging on the tool's spindle (the app shows it as clockwise
or counter-clockwise); `"both-ways"` is refused,
as are surface groups, and it has no slopes. Each point is laid on the part
as scallop's are, and where the check of a move breaks the spiral the pieces
are linked. Where the ground above the Bottom is in separate pieces, as two
copies of a part on a sheet, two models in one setup or two bosses, each
piece is cut as a spiral of its own, as it would be alone: first the one
whose middle is nearest the area's least corner, then each next the one that
starts nearest where the last ended, the linker joining them. A piece that
is no chain of ring-shaped bands, each inside the next, ending in one with a
single peak refuses the whole operation, saying where: a floor with two deep
places, which wants a boundary for each, a band round two holes, two parts
nearer than the tool's diameter, whose ground is one piece round both. Where
it crosses a sharp edge that is no flat between two
strips, as a pocket's sharp corner, it turns with it, and CC227
says where. It suits a bowl or a dish: a floor, a wall and a rim. Its
stepover starts as parallel's.
The grain finish (`"grain-finish"`, a working name) cuts the same surface
as a bowl's inside is commonly cut with a bowl bit: its floor across in
passes with the grain, then round along its walls
([decision 0067](decisions/0067-grain-finish.md)). Ground gentler than
`split` (degrees from level, 22.5 to start) is cut by lines along the
stock's grain (`material.grain`), back and forth, a stepover times the
split's cosine apart seen from above, so no more than `passes.stepover`
apart along ground as steep as the split; strip by strip, so each pass goes
on to its neighbour on the same side. Each ring of steeper ground is then
cut by a 3D spiral of its own, the smallest first, which starts with a turn
along the split's edge over the lines' ends; `direction` is its, as the 3D
spiral's. Gentle ground narrower than the tool is the turns' (a narrow rim);
a steep knoll that goes round nothing is the lines'. It refuses, cutting
nothing, where the stock does not say which way its grain runs or the
setup's places stand it different ways (CC113), and
where the steeper ground is no ring round gentler ground, as a wall along
one side only or a bank across from edge to edge (CC114), saying where and
what to try: another split angle, or a boundary that keeps to one wall. A ring the
spiral itself cannot cut is refused as the 3D spiral's is.
Contour (`"contour"`) cuts passes round the part at levels a stepdown
apart (`passes.stepdown`, 1 mm to start), each where the tool touches the walls
at its height, and one at the foot of every wall standing on a flat, from the
part's top to its bottom unless `heights` says otherwise
([decision 0010](decisions/0010-contour-and-flat.md)). It climbs unless
`direction = "conventional"` or `"both-ways"`, cuts `order = "by-depth"` (each
level before the next) unless `"by-area"`, and keeps to `slope_from` and
`slope_to`. From a level's last ring to the next level's, where that starts
beside where the last ended, it goes down the wall rather than off and down, by
a *smooth* transition: along the lower ring at no more than the
ramp angle (`linking.ramp_angle`, 2°), then once round it from where the ramp
reaches it. Where it may not stay down (`linking.stay_down = 0`) it lifts as before.
Into each level otherwise it comes down onto its lead beside the wall. Ramp
(`"ramp"`) cuts contour's rings, gone down wall by wall without
stopping, round and round each a stepdown (`passes.stepdown`, 1 mm to start)
each time, from the wall's top to its foot
([decision 0027](decisions/0027-ramp.md)). A wall is the rings one below another
round the same piece of the part, or the same hole in it. Each is entered from
the level above its top ring (the Top, the stock's top unless set, for the
first), along that ring down to its level, then, but on the first wall cut,
once round it there; from there down to each ring below with the tool on the
part at every height between; and once round the last at its level, and round
any on the way that runs along a ledge, at a flat face the ring below is out
past. Where the part stands between one ring and the next, as from the floor of
a notch to the ring round the outside below it, it goes over. It goes
down at no more than the ramp angle (`linking.ramp_angle`, 2°)
and no more than a stepdown each time round the longer of two
rings one above the other. It climbs unless `direction = "conventional"`, adds
a level at each flat face unless `flat_areas = false`, keeps to `slope_from` and
`slope_to`, and lifts to the retract height between walls, going to the nearest
next; it starts each at its top ring's point nearest the lower left of the box
round it. A ring the boundary or
the slope range breaks open is cut at its level after the walls, as contour cuts
it. Pencil (`"pencil"`) runs the tool along where it touches
the part in two places at once, the inside corners and valleys a larger tool
before it left ([decision 0028](decisions/0028-pencil.md)): every crease
between faces that meet sharper than `bitangency_angle` (20°),
the angle between the two places it touches, and the foot of
every wall it reaches where what is below faces the wall at that angle or more,
its side against the wall and its end below; not the top of a fillet a ball
fits. Each point is where the tool rests dropped onto the part there. A stretch
falling down an upright corner as steeply as a plunge is left to the linker, and
it comes straight down onto each line, never ramping. `overthickness`
(none) finds the lines for a tool that much larger all
round and runs this one along them. `stepovers` (none)
adds passes either side of each line, `passes.stepover` apart along
the surface (half the tool to start), as scallop's are, cut from the
outermost in before the line. It cuts `direction = "both-ways"` (each line from
its nearer end) unless `"climb"`, the wall on the tool's
right with a clockwise spindle, or `"conventional"`, the other way; the
nearest line next, staying down within five tools. A cone
takes no overthickness. Project (`"project"`) drops curves onto the part
([decision 0029](decisions/0029-project.md)): the edges picked
(`selection.edges`, open or closed, joined end to end where they meet), each
seen from above and dropped onto the part, the tool run along it where it
rests there, within the boundary (the part's silhouette with the tool's centre
in it, to start), in the order picked. A closed curve runs clockwise seen from
above, and an open one as picked, from its first
edge's start, with `direction = "one-way"`; `"other-way"` reverses both; and
`"both-ways"`, as a new one starts, runs each as one way but an open curve from
whichever end is nearer where the last left the tool. Each closed curve starts
where the last left off, at its nearest point. `axial_offset` (none)
runs every pass that far above where the tool rests, below when
negative. It has the slopes, and no stepover; its boundary cannot be its picks,
which are its curves. It lifts to the retract height between curves, however
near, and comes straight down onto each along its lead. Morph
(`"morph"`, [decision 0030](decisions/0030-morph.md)) cuts passes between two curves picked as a project's are (`selection.edges`, both
open or both closed), each a step of the way from the one to the other, seen
from above and dropped onto the part within the boundary (the part's
silhouette with the tool's centre in it, to start). A point a fraction of the
way along the one is matched with the point as far along the other, and every
pass is the same step from each to its match, so the passes change shape from
the one curve into the other, as many as keep each point of one within the
stepover (parallel's, to start) of its match on the next. Two open curves are
matched end to end, the second turned round where it runs the other way; two
closed ones both run clockwise, the second started where the matched points
are closest on the whole. The passes start at the curve nearer the work zero.
With `direction = "one-way"` each runs as the first curve picked runs;
`"other-way"` reverses them; and `"both-ways"`, as a new one starts, turns each
the other way from the one before, the first, open, from its end nearer the
work zero, and closed, anticlockwise. It has the slopes; its boundary cannot be
its picks. It stays down between passes within 50 mm, as parallel does, and
comes straight down onto the first along its lead.
Flat (`"flat"`) clears each flat face of the part between
the top and bottom at its own height, in rings a stepover apart in from its
edges, climbing unless conventional (`"both-ways"` is refused, as each ring is
closed), `order = "outside-in"` unless `"inside-out"`; its stepover starts as a
pocket's. Each ring has what it
cuts on the side asked: the walls beyond it, or the floor still to cut. From
the outside in, the ring along the edges has its walls there, a ring round
an island going the other way from one along the outer walls, and the rings
inside it the floor inside them; a ring along walls and edges with nothing
past them goes the way the longer of the two asks
([decision 0106](decisions/0106-flat-rings-climb.md)). Spiral (`"spiral"`), radial
(`"radial"`) and morphed spiral (`"morphed-spiral"`) are patterns laid out seen
from above and dropped onto the part
([decision 0011](decisions/0011-patterns-dropped-onto-the-part.md)), each with
the slopes and a stepover that starts as parallel's. Their slopes are
the range asked for and nothing else, both ends included. Ground steeper than a
plunge, where the range takes it in, is left to level rings round the walls, as
parallel leaves it, and the rings cut the way `direction` asks, climbing where
it is both ways or a radial's or parallel's. A pass is broken where it falls
further than a cut step (CC204). A spiral and radial spokes
turn about `centre = [x, y]` (the boundary's middle unless given) from
`inner_radius` to `outer_radius` (0, and all of the boundary); a spiral climbs
unless `direction = "conventional"` or `"both-ways"`, which a new one is
written with: turning to climb, each piece the part or the
boundary cuts it into taken from its nearer end. It runs outside in unless
`order = "inside-out"`; spokes
run from `angle_from` to `angle_to` degrees (0 to 360), `direction =
"both-ways"` unless `"outward"` or `"inward"`. A morphed spiral turns from the
boundary's shape into its `centre`, the point furthest inside unless given, its
laps no more than a stepover apart, its `direction` and `order` a spiral's. Pocket clearing (`"pocket-clearing"`) clears each
level in rings a stepover apart in from its edges, cut from the middle out so the
ring along the walls is last, climbing unless `conventional = true`, with a level
on each flat face unless `flat_areas = false`, and skips a ring shorter than
`min_ring_length`, 3 mm unless given. An
operation's geometry is four settings, each read only by the strategies
`StrategySpec::uses` says: `selection`, the faces and edges picked on the
models; a 3D operation's `boundary`, which keeps
it to the stock (the default), the part's bounding box or silhouette, or the
selection, with the tool's `containment` and an additional offset (`margin`);
a 3D finish's `surfaces`, the faces it machines and those it keeps clear of
(below); and a 2D operation's `outline`, what it cuts round or clears. `heights` holds
the clearance (where the tool arrives and leaves, 10 mm over the stock), the
retract height (`heights.retract`, each height a `ref` it is measured from and
an `offset` above it, 5 mm over the stock's top: where a full retraction goes,
and the highest a strategy that stays down lifts) and the top and bottom it
cuts between. A finish laid over the part (parallel, spiral, radial,
morphed spiral, pencil, project or morph) never goes below its Bottom: the
Bottom given, or else the models' bottom. A point the strategy laid under
it by no more than the job's tolerance is raised onto it. Its leads stay
above it too. A
tool dropped beside a foot that stands on nothing would otherwise rest on
its side against the foot's edge, its tip below the foot by up to its
radius, which is the bed where the model stands on the stock's bottom
([decision 0104](decisions/0104-nothing-below-the-stock-unasked.md)). Such
a finish is kept below its Top only where a Top is given. Its feeds are `passes.feed` (cutting, 1200 mm/min),
`linking.plunge_feed` (straight down into the stock, 300) and
`linking.retract_feed` (up out of a cut, 1500), and its spindle speed
`passes.rpm`, the tool's where it is left out. `passes.max_cut_step` (0.5 mm)
is the farthest a pass may drop almost straight down while cutting; one that
would drop further ends there, and the tool lifts and comes in again below. `passes.stepdown`
cuts in several depths, shared the same way: adaptive and pocket clearing must have one,
profiles, pockets, 2D adaptive and facing cut the bottom in one pass without
(and a new one starts so), a circular starts with one at a millimetre,
a slot and a trace start without, and
parallel, a 2D chamfer, bore, thread and drilling never read it. An operation may be
turned off (`enabled = false`), which leaves it in the job but out of every run,
check and post.

```toml
[[setup.operation]]
name = "finish"
strategy = "parallel"
tool = "finish-4-ball"
boundary = { kind = "silhouette", containment = "center", margin = 1.0 }
heights = { clearance = { ref = "stock-top", offset = 10.0 }, bottom = { ref = "model-bottom" } }
```

**Faces machined and avoided** (`[setup.operation.surfaces]`) are groups of
faces a 3D finish machines or keeps clear of
([decision 0033](decisions/0033-surface-groups.md)). Each
`[[setup.operation.surfaces.group]]` is faces picked on the models (`faces`, as
a selection's are), `action = "machine"` or `"avoid"`, and offsets of its own in
millimetres, `radial` beside and `axial` down (none, which is not written),
added to the operation's stock to leave: on a face machined, more stock left on
it; on a face avoided, how far the tool keeps from it. `model` says what is done
with every face in no group: `action = "machine"` unless `"avoid"`. Each group's
faces are met by the tool grown by its offsets, and the tool rests on whatever
is highest. A pass is kept where the tool touches a face machined and cut out
where it touches only faces avoided; touching both at once, it is machined. What
is cut out is not lifted over: the pieces either side are passes of their own,
and a link that would stay down resting on or rubbing a face avoided lifts
instead. A flat avoided gets no passes from flat finishing; contour, ramp and
the rings round the walls of a finish over the part keep a level at it, raised
by its clearance, so a wall machined standing on a floor avoided is finished
down to there. A face picked once is machined or avoided on every copy a sheet
lays. Parallel, scallop, spiral, radial, morphed spiral, pencil, project, morph,
contour, ramp and flat take them. Left out, as every operation starts, the whole
part is machined, as before there were groups.

The job refuses groups on any other strategy, roughing among them, an offset
below zero or not finite, a group with no faces, a face of a model the setup
does not machine, and the model avoided with no group machined, which leaves
nothing to cut. The run refuses a face in two groups. A V-bit or chamfer mill
keeps clear of faces avoided as any tool does: grown by a clearance it is no
longer a cone, but it is exactly three convex pieces, its rounded tip, its flank
moved out and its rounded rim, each dropped exactly (decision 0087). It cuts
faces machined to size, so the job refuses it on a group machined with offsets
of its own, as it refuses its stock to leave. An operation
turned off is not checked, so its groups may be unfinished. CC111 fails a program
that comes within an avoided face's clearance anywhere it feeds, its links,
leads and ramps included, as posted. `camcraft post` cannot pick faces.

```toml
[setup.operation.surfaces]
model = { action = "avoid" }

[[setup.operation.surfaces.group]]
action = "machine"
radial = 0.5
faces = [ { model = "part", index = 3, at = [1.0, 2.0, 3.0] } ]

[[setup.operation.surfaces.group]]
action = "avoid"
axial = 1.0
faces = [ { model = "part", index = 7, at = [4.0, 5.0, 6.0] } ]
```

This finish avoids the whole part but one face, which it machines leaving half a
millimetre more beside it, and keeps a millimetre above another.

**2D profiles and pockets**
([decision 0005](decisions/0005-2d-profile-and-pocket.md)): their `outline` is
what they cut round or clear: the part's silhouette (the default), or
`outline = "selection"`, the picked faces and edges. The tool's centre goes its radius, plus the stock to leave
sideways, beside it: outside (the default, cutting a part out), inside (cutting a
hole out) or on it for a profile, inside for a pocket. Each is cut from the top
(the stock's, unless given) down in even levels no deeper than `passes.stepdown`
(without one, the floor in one pass), to its
floor: the bottom given, or else the lowest picked point in each area, so pockets
picked at different depths each go to theirs, or the part's bottom. Floors of a
pocket (and of a 2D adaptive's) that touch, a stepped pocket's or an island's
top and the floor round it, are cleared together down to the highest of them,
then the lower ones from there down to their own, where the faces picked are
all the floor there is; a profile goes to the lowest. A picked floor the tool
is too wide for is left, and the run says how many are (CC207). A top or
bottom measured from the selection (`ref = "selection"`) is each area's own: the highest or lowest point picked in it, plus the
offset, so `bottom = { ref = "selection", offset = -0.5 }` cuts half a millimetre
under every picked loop. A pocket clearing or facing operation measures one from all its
picks; a clearance never is, nor a top or bottom of an operation whose picks
are holes (drilling, bore, circular, thread), and nothing picked is refused. A profile
cuts each ring all the way down before the next, and never a ring before the
rings inside it, so a part's holes are cut while it is held; a pocket clears
from its middle out, the wall last. Both climb unless `conventional = true`, and
their order is their own, so they are not reordered. A V-bit profiles only on
the outline. The radial stock to leave, negative included, moves the cut out
from the outline, or in; floors are still found among the picks on the outline
itself. A ring follows the model: where the outline runs round
one of the model's round edges that lies level, the ring is that circle's arc,
and the corner the tool's centre turns round a sharp one is an arc about the
corner, each posted as one `G2` or `G3`. Rings are checked against the polygon
clipping, which decides what the shape is (where a narrow neck closes or a small
hole vanishes), and a ring that is not the same shape, within twice the
tolerance, follows the polygon instead.

A pocket, a 2D profile beside its outline and contour finishing have
**finishing passes** when asked for (`passes.finishing`; off without it, and
cutting exactly as before). A pocket's clearing stops their
stepovers short of the walls, and once each level is cleared they go round the
walls with the side of the tool, the innermost first, the last at the walls.
A profile's ring is cut at each level all their stepovers out into the waste
first, then each finishing pass nearer the wall, the last at it; ramped into,
that first ring goes down in its one spiral and the finishing passes follow
at each level, each on and off along its own leads. Contour finishing's, at
each level, are the rings the tool grown by each stepover meets the part
at, the outermost first, then the ring at the walls, each wall's together
before the next wall's: a ring further off than the operation's boundary is
cut only within it.
`passes` says how many (one), `stepover` how far apart they are (a tenth of the
tool), `feed` how fast the last goes (the cutting feed), and
`repeat = true` cuts the last twice, for a tool that springs from the wall. The
pocket's leads (`linking.leads`, on unless turned off) take the tool onto the
first pass and off the last, level, in what is cleared; between passes it
stays down.

```toml
passes = { stepdown = 3.0, stepover = 2.5, finishing = { passes = 2, feed = 900.0 } }
```

```toml
[[setup.operation]]
name = "cut out"
strategy = "profile"          # side = "outside" | "inside" | "on"
tool = "quarter-upcut"
heights = { bottom = { ref = "stock-bottom", offset = -0.3 } }
passes = { stepdown = 3.0 }
```

**Facing** (`"face"`) cuts the stock's top flat: straight passes across its
footprint grown by `stock_offset` (0) all round and, on each side, by its
padding, `padding_left` (−X), `padding_right` (+X), `padding_front` (−Y) and
`padding_back` (+Y), each 0 and written only where set; padding that leaves
nothing across X or Y is refused, naming the sides. A negative padding holds
that side: the cutter goes to the faced area's edge there and no further, so
that much of the stock is left standing, as beside a fence or a clamp. Passes
are cut off a radius in from a held side and joined straight along it, a cut
along each held side the passes cross takes its edge clean, a corner between
two held sides keeps a fillet of the tool's radius, and each level starts off
the stock past a free side where a pass ends there, else ramps in along the
pass; two held sides nearer than the tool is wide are refused. The passes run at `angle` degrees
from X (0), spaced
evenly no more than the stepover apart, the outermost with the tool's centre
on the area's edges. The tool comes onto each level, and leaves it, with its
centre `pass_extension` off the area (left out, the tool's radius; a new one
starts with half the tool and the tolerance, just clear). No end of any pass
comes before every point of the strip it cuts, half the spacing either side
of it, is within the tool's radius of it: at an angle, with an extension
shorter than the radius, a pass runs on past the extension as far as that
needs. `direction = "both-ways"` (the default) goes back and forth without
lifting, turning from the end of each pass into the next at the cutting
feed, no further off the area than the pass extension, or half the spacing
where that is more; the passes end no nearer than half their spacing short
of that, and never inside the area. Along X or Y the turn is a half circle,
its diameter the distance between the passes; at an angle, where the two
passes reach their places at different points, it is two arcs of one radius
and a straight along the extension between them, the radius the most that
lets each pass end at its place. `"climb"` or `"conventional"` cuts every
pass one way, each run the full extension off at both ends, the linker
bringing the tool back between
([decision 0076](decisions/0076-facing-turns-along-a-half-circle.md)).
Where a setup's blocks stand apart, facing faces each group of them on its
own, from its own top, nearest next, and goes between them by a rapid at
the clearance height ([A job file](#a-job-file), decision 0091).

**Bore and circular**
([decision 0022](decisions/0022-bore-and-circular.md)) cut round holes and bosses,
picked by their walls (`selection.faces`). A face whose edges
are circles about one upright axis, all one size, is a straight round wall; a
tapered one is refused, as is one lying over. The faces of one wall, as a file
splits a cylinder into halves, are one wall, from the highest of them to the
lowest. Which side the stock is on says whether it is a hole, cut from
inside, or a boss, cut round from outside. Each is cut from its wall's top down
to its bottom, unless a Top
or Bottom is set, which then goes for every one. Where stock stands above that
top as the operation starts, in the way of its passes (nothing faced it, or a
facing left some), it is cut from the top of that stock, as a hole is drilled:
the helix, or the levels, start there. The floor is raised by the
axial stock to leave, and the tool's centre is its radius and the radial stock
to leave off the wall. A hole no wider than that is refused, saying so: drill
it, or use a smaller tool. Holes are cut from the first picked, then always the
nearest.

`multiple_passes` (off) cuts `stepovers` (2) passes out
to the wall, `passes.stepover` apart (half the tool to start), the last at the
wall; from the middle out in a hole, from outside in round a boss. Off, the
wall alone. A hole's pass that would be past its middle is left out, and the
run says so (CC222). A hole the passes do not reach the middle of is left with
a core standing in it, and the run says so (CC218): through the part, it comes loose. Both climb unless
`conventional = true`; climbing with a clockwise spindle goes anticlockwise
round a hole and clockwise round a boss. `repeat = true`
cuts the last pass twice. Each pass comes onto its circle along the
leads (`linking.leads`, on unless turned off: a straight, a twentieth of the
tool to start, then a level arc a tenth of it, tangent to the circle) and goes
off along them, in the hole, made smaller where the hole has no room for them
and left out where it has none even for a quarter of them; round a boss,
outside it. `lead_to_center = true` leads on from the hole's centre and back to
it instead, a half turn each way. Down onto the leads and up off them is the
linker's vertical arc, the leads' `vertical`. Every pass of either is entered
so, from the safe distance above the stock, and lifted out of after: none
ramps or stays down.

A bore goes down a helix round each circle from the top to the bottom, at
`ramp_angle` (2°) from level: each turn as far down as the
angle takes it round the circle the tool's outer edge sweeps, the pass's
circle widened by the tool, or with `use_ramp_angle = false` at `pitch`
millimetres a turn (1); then once round level at the bottom, and off
along the leads. A helix that would fall more steeply than a plunge round a
small circle is refused. It has no multiple depths: each pass is the helix all
the way down, and between passes it lifts out and comes down to the top again.
Its finishing pass (`passes.finishing`) is one, at
the cutting feed: the passes before it stop its `stepover` (a tenth of the
tool) short of the wall. Its `passes`, `feed` and `repeat` are a pocket's, and
not read.

A circular cuts each circle level by level, a stepdown apart (on to start,
a millimetre): each level a whole stepdown and the last
what is left, or evenly with `even_stepdowns = true`. At each
level each pass comes on along its lead, goes once round and leads off, from
the middle out; the first at each level goes down its
vertical lead into the stock still there. A repeat cuts the wall's pass
twice at the last level.

Every cut of either is a true arc or helix about the hole's axis, posted as
`G2` or `G3`. Neither has smoothing, feed optimisation or a shaft and holder
mode of its own; the checks still sweep the whole tool.

```toml
[[setup.operation]]
name = "bore"
strategy = "bore"             # or "circular"
tool = "flat-6"
multiple_passes = true
stepovers = 3
selection = { faces = [{ model = "part", index = 12, at = [37.0, 10.0, 16.0] }] }
passes = { stepover = 3.0 }
```

**Thread** (`strategy = "thread"`,
[decision 0026](decisions/0026-thread.md)) mills a thread into each round
hole with a thread mill, and with nothing else. Holes are picked by their walls,
as a bore's are, and cut in the same order; a boss's wall, an outside thread,
is refused. Each pass goes down the hole's centre to below
the hole's bottom, along a straight to an arc a tenth of the tool across, round
it a quarter turn onto the thread's circle on +X, round the helix at the pitch
from the bottom of the wall to its top, off round an arc the same size and back
along a straight to the centre, then up. The helix is cut in half turns from
where it starts and what is left, each a `G2` or `G3`. The tooth's point goes
round a circle the tool's radius in from the wall and half `pitch_diameter_offset`
out (none): with none it only touches the wall, with a millimetre it cuts half a
millimetre into it. The thread runs from the wall's bottom to its top unless a
Top or Bottom is set, which then goes for every hole.

`pitch` is the thread's pitch: a new thread takes the thread mill's own, by
the expression `tool_type == 'thread mill' ? tool_threadPitch : 1mm`;
a file that leaves it out has 1 mm. A pitch the tooth is not ground for is said.
`hand = "right"` (or `"left"`) and `conventional = true` decide which way it
winds and goes: a right-hand thread climbing rises anticlockwise from the
bottom; conventional falls clockwise from the top; a left-hand
thread climbing falls anticlockwise from the top, and conventional rises
clockwise from the bottom. `multiple_passes` (off) cuts `stepovers` (2) passes,
each `passes.stepover` (1 mm) further in than the next, the last at the thread,
each from the centre and back; one past the hole's middle is left out and said.

The leads are `linking.leads`: the arc's `radius` (a tenth of the tool, made no
wider than half the thread's circle) and `sweep` (90°), and with
`lead_to_center = false` a `straight` (a twentieth of the tool) before the arc,
along it, where the tool comes down beside it, instead of the hole's centre
(`lead_to_center`, on). With `helical_leads` (on) the arcs rise as the helix does, at its pitch round
its circle: the lead in starts below the thread's bottom by the arc's length at
the helix's slope, 0.117 mm in a hole 16 across with a 9.14 mm thread mill at
1.75 mm, and the lead off ends as far past its top. In a blind hole whose
thread runs to its floor that goes into the floor: the run
says where and how far (CC224), and the part check fails there (CC107). Set the
Bottom that much higher, or `helical_leads = false`, whose leads are level at
the thread's ends. A thread has no vertical leads: it comes straight down the
centre and goes straight up from it. Between holes it lifts to the retract
height (`retraction = "full"` to start). It has no
stock to leave, multiple depths, smoothing, feed optimisation or shaft and
holder mode.

The model has a plain hole, so a thread cut into its wall would be a gouge. It
is meant: where the thread cut, the part is checked as threaded, the hole's wall
moved out by half the pitch diameter offset, down to the thread's bottom, and
nowhere else (`OperationResult::meant`). A thread cut deeper than asked, or a
cut anywhere else, is still a gouge.

A **thread mill** (`kind = "thread-mill"`) is a single-profile thread mill:
a tooth `diameter` across at its point, a V of its profile `angle`
(60° unless given) one `pitch` tall, its root at the tip, on a neck as narrow as
the root up to `shoulder_length`. It needs its pitch. Seen from above, as the
simulator cuts and the drop-cutter drops it, it is its tooth's lower flank: a
flat at the root's radius, rising at half the profile angle from level to the
point half a pitch up, and as wide as that above it, since the simulated stock is a
height field and cannot hold a thread's undercut. Its neck, at the root, is
what the shank check sweeps above the tooth, so it keeps off the thread the
tooth cuts. The M12 x 1.75 thread mill below, 9.14 mm across, has a root
6.109 mm across, its shoulder diameter.

```toml
[tools.m12]
kind = "thread-mill"
diameter = 9.14
pitch = 1.75
flute_length = 1.75
shoulder_length = 22.0
shank_diameter = 9.525

[[setup.operation]]
name = "thread"
strategy = "thread"
tool = "m12"
pitch_diameter_offset = 0.4
selection = { faces = [{ model = "part", index = 12, at = [-47.0, 35.0, 10.0] }] }
```

**Drilling** (`"drill"`) drills each hole picked by its round top rim
straight down to its bottom, where its round wall ends, or to a picked bottom
rim or a Bottom height. It starts from the rim, or, where stock stands over
the rim as the operation starts (nothing faced it, or a facing left some),
from the top of that stock over the hole: it feeds down from 2 mm over
where it starts, backs out to there between pecks, and counts its pecks
down from where it starts. Its keys
([decision 0083](decisions/0083-metals.md), stage 7, for the last four):

- `peck`: how deep each peck goes, backing out of the hole between them to
  clear its chips. Left out, each hole is drilled in one go.
- `peck_by_depth` (off): each hole pecked as its depth needs, in drill
  diameters: in one go to 3, with pecks that back off 0.5 mm to break the
  chip and stay in the hole to 5, and with pecks out of the hole past that,
  each coming back down the hole at rapid to 0.5 mm over where it had got
  to (`peck` alone comes back down at the feed, as it always has). A peck
  is `peck` deep where given, and one diameter of the drill where not.
  A new drilling in a metal stock has it on.
- `break_through`: a hole through the part (its wall ends at a face looking
  down, or at a chamfer, countersink or round on the far face that widens
  out below it) is drilled past where its wall ends by the drill's point,
  `(d / 2) / tan(point / 2)`, 1.80 mm for a 6 mm drill at 118°, and this many
  millimetres more, so its whole diameter comes out. Left out, a hole through
  is drilled to its far face, as before. A new drilling has it at 1 mm. Where
  a drill so goes below the stock's bottom, the run says how far, as a
  warning: stand the stock on a spoilboard or on parallels clear of the
  holes. It is not read where the drilling has a Bottom, which says itself
  how deep the holes go, and CC266 says so.
- `spot` (millimetres): only spot each hole, down until the drill's point is
  this wide at the hole's top, `(spot / 2) / tan(point / 2)` deep, to start a
  drill true; wider than the hole it chamfers it, which the checks find cut
  into the part unless the model has the chamfer. Its tool must be
  a drill no narrower than the spot. `break_through` is not read where the
  drilling only spots. Left out, the hole is drilled.
- `dwell` (seconds): pause at the bottom of each hole. Posted as the drill's
  moves, a `G4` after the move to each bottom, written as the profile's
  control reads it (Masso in whole milliseconds, the rest in seconds); with
  canned cycles, `G82`, unless the holes are pecked too, which no cycle
  does, when they are posted as moves.

```toml
[[setup.operation]]
name = "holes"
strategy = "drill"
tool = "drill-6"
peck_by_depth = true
break_through = 1.0
dwell = 0.5
selection = { edges = [{ model = "plate", index = 0, at = [-23.0, 35.0, 20.0] }] }
```

**Slot** ([decision 0023](decisions/0023-slot-and-trace.md)) mills slots
along their middles. A slot is picked by the edges
round its floor (`selection.edges`; the app takes the whole loop at a click),
or by its floor (`selection.faces`). The loop must lie level and close, and be a
slot's: two sides a constant width apart, straight, arcs about one centre, or
several of either, with a round end at each end half that width across. A loop
that is not one is refused, saying so, as is a tool wider than the slot. Each
slot is cut from the Top (the stock's unless set) down to its own floor, the
height of its picked loop, raised by the axial stock to leave; a Bottom set
takes every slot there. It has only axial stock to leave.

It cuts the middle only: a tool narrower than the slot
leaves its walls, half the difference on each, and the run says how much
(CC219, a note); finish them with a 2D contour. Each slot is one pass. The tool
comes down to `ramp_clearance_height` (2.5 mm)
over the Top above the slot's start, then ramps back and forth along the whole
middle, end to end, at the ramp feed, every leg falling as far, to the floor;
then goes once along the floor at the cutting feed from the end the ramp ended
at to the other. A leg falls no more than half of `linking.ramp_stepdown`
(the most there and back: the stepdown, or
without multiple depths `Math.min(tool_fluteLength * 0.75;
tool_diameter * 0.1)`, a tenth of a common end mill), and no more steeply than
the ramp angle. So a 6 mm end mill ramps 6.5 mm down a slot in 22 legs of
0.295 mm. With multiple depths (a millimetre a level
when ticked), each level a whole stepdown and the
last what is left, each ramped down to from the level above along the middle
and cut along. `repeat =
true` goes along the floor a second time, back
the way it came; `backoff_distance` (none) backs the tool along the middle off
the end wall before it lifts. Each slot starts at its end lowest in X, then in
Y; the slot starting nearest the work zero is cut first, then always the one
starting nearest where the last ended, or in the order picked with
`preserve_order = true`. Between slots it lifts, or stays down within twice the
tool. A curved slot's middle is posted as `G2` or `G3` arcs, its ramp legs as
helices.

```toml
[[setup.operation]]
name = "slot"
strategy = "slot"
tool = "flat-6"
backoff_distance = 0.5
selection = { edges = [{ model = "part", index = 31, at = [0.0, 3.0, 6.0] }] }
passes = { stepdown = 1.0 }
```

**Trace** ([decision 0023](decisions/0023-slot-and-trace.md)) follows
picked edges (`selection.edges`), open or closed, each at its own
height. Edges joined end to end, where exactly two meet at a corner, are
followed as one; a round edge lying level is followed as an arc and posted as
one. A closed curve runs anticlockwise seen from above; an open one from its end
lowest in X, then Y, then Z. `compensation` is
`"center"` (the default), the tool's tip on the curve; `"left"` or `"right"`,
its centre the tool's radius and the radial stock to leave to that side of the
curve as it runs, its corners rounded outside and trimmed inside, and a curve
too tight for that refused. Left of a closed curve is inside it, and climbs
with a clockwise spindle. A V-bit traces only on the curve. Every pass is moved
up by `axial_offset` (negative goes below the curve) and the axial stock to
leave; on the curve, it has no radial stock to leave. An open curve's passes run
on past each end along it by `pass_extension`. What of a pass is steeper than
`max_angle` (90°: all of it) is left out, the pass broken there, and said
(CC220).

With multiple depths (off to start, a millimetre a level when ticked), each
curve is cut `stepdowns` (1) stepdowns above itself, then on itself.
`order = "by-depth"` (the default) cuts every curve at a level before the next; `"by-area"` each curve all the way
down first. `both_ways = true` cuts an open curve's levels back and forth.
`repeat = true` cuts each curve's last pass twice. Curves are followed from the
first picked, always to the nearest next, or with `preserve_order = true` in
the order picked. Between passes it lifts to the retract height
(`linking.retraction = "full"` in a new operation; a
job file that leaves it out has the minimum, as every other), and plunges onto
the next: it has no ramp. With `keep_tool_down = true` it stays down over the
part between passes no further apart than the stay-down distance (50 mm).
`lead_in` and `lead_out` (off) come down onto each pass and go up off it along
a vertical arc of `linking.lead_radius` (a tenth of the tool). It has no Top or
Bottom.

```toml
[[setup.operation]]
name = "groove"
strategy = "trace"
tool = "ball-3"
axial_offset = -0.5
selection = { edges = [{ model = "part", index = 14, at = [10.0, 0.0, 12.0] }] }
linking = { retraction = "full" }
```

**2D chamfer** (`strategy = "chamfer-2d"`,
[decision 0024](decisions/0024-chamfer-and-2d-adaptive.md)) chamfers picked
edges with a cone, a chamfer mill or V-bit, and nothing else. Edges are
picked (`selection.edges`; the app takes the loop an edge lies in at a click,
or the edges running on smoothly from it), or faces (`selection.faces`), every
edge round which is chamfered. Edges joined end to
end are one; which side of each the part is, it finds from the part: level with
the edge or above it on one side, lower on the other. An edge it cannot tell
is refused, saying where.

The chamfer is the line the tool's flank runs along, square to the edge: `width`
(none) in from the edge at its height, falling at the
cone's angle. On a sharp edge that is a chamfer `width` across; on a chamfer
the model has, picked by its lower edge, it is the model's own face, moved
`width` further into the part. `tip_offset` (1 mm)
takes the tip that much further down the line, below the chamfer's lower edge,
so the chamfer is cut with the flank and not the point: the tool's axis is its
tip's radius and the tip offset's share of the flank out from the edge, and its
tip the width's depth and the tip offset below it. A chamfer whose top the
flank does not reach is refused, as is any tool but a cone. `clearance`
(a tenth of the tool in a new operation, none in a
file that leaves it out) keeps the tool, grown by it, off the part's faces other
than those the chamfered edges join: where it would come nearer, the tool is
lifted, the chamfer is narrower there, and the run says so (CC221). Where it
would be lifted past cutting, as beside a taller wall the edge runs up to, that
stretch is left out, and the run says that (CC221).
A face an open edge ends at, as a block's end is, does not hold it off where
the chamfer runs out through it: on the part's side of the edge, no higher
than the edge. A wall standing over the edge there does.
Set it to zero for a chamfer the model has, whose top edge joins a face
the picked lower edge does not.

Each edge is cut once, climbing: the part on the tool's right with a clockwise
spindle, its outside corners rolled round.
It comes onto each pass along a straight square to it from the waste, a tenth
of the tool, and leaves the same way. `finishing_overlap` (none) takes a closed edge's pass on past
where it started before it leaves. Edges are chamfered from the first picked,
then always the nearest, or in the order picked with `preserve_order = true`.
Between passes it lifts to the retract height (`linking.retraction = "full"` in
a new operation). It has no levels, no Top or
Bottom, and no stock to leave.

A chamfer on a sharp edge cuts into the part on purpose. The run keeps each
edge's chamfer as it was asked, and the part the finished stock is verified
against is lowered to it where the chamfer cut, on the part's side of the edge
and within the flank's reach: a chamfer of the width asked is no gouge, and a
cut deeper than it, or anywhere else, still is.

```toml
[[setup.operation]]
name = "break edges"
strategy = "chamfer-2d"
tool = "vbit-90"
width = 0.5
tip_offset = 0.5
clearance = 0.6
selection = { edges = [{ model = "part", index = 21, at = [-20.0, 18.0, 20.0] }] }
```

**Engrave** (`strategy = "engrave"`,
[decision 0025](decisions/0025-engrave.md)) engraves picked shapes with a
cone, a V-bit or chamfer mill, and nothing else. A shape is picked by the edges
round its rim (`selection.edges`; the app takes the whole loop an edge lies in
at a click), each loop engraved from its own height; or by its floor (`selection.faces`), whose edges are its outline,
engraved from the top of the faces standing round it, the surface it is sunk
into. A loop inside another is an island of it, and its outline is part of the
shape's. Picked edges that do not close round a shape are refused, saying where.

At each point the tool's flank touches the outline: it goes as deep as the
circle round its axis that fits in the shape and touches the outline, at the
cone's angle, less its flat tip, and no deeper than `depth` below the
Top. Left out, `depth` is 0.95 of how deep the flank
reaches, `0.95 * (diameter - tip_diameter) / 2 / tan(angle / 2)`:
2.85 mm for a 6 mm 90° V. Deeper than the flank reaches is
refused. So in a shape wider than the V reaches at that depth the tool runs
round the outline that far in, at the depth; in a stroke narrower than that it
runs along the stroke's middle, as deep as touches both walls; at a convex
corner sharper than `sharp_corner_angle` (165°,
between the corner's edges) it runs up the bisector into the corner at the
surface and back down; a blunter one it goes round. A flat tip leaves out what
is narrower than the tip, where it would only ride the surface.

The path is a walk round each loop of the outline, anticlockwise round the
outside and clockwise round an island, the shape on its left: at each point of
the outline the centre of the largest circle that fits in the shape and touches
the outline there, no larger than the depth allows. Along a straight wall that
centre runs straight, and is one move; round an arc, or a reflex corner at the
depth, an arc, posted as `G2` or `G3`; where it is pulled by a corner, as a
reflex corner pulls a stroke's middle into a parabola, moves within half the
tolerance. Each walk starts at the loop's lowest, then leftmost, corner it runs
into, at the surface, so it goes in without a plunge into the stock, and what
it would go back over at its end, cut already, is left off. Shapes are cut in
the order picked, each outline before its islands; an island whose walk meets
the outline's, in a channel narrower than the V reaches across, is gone round
from where they meet, in the same pass. With multiple depths (off to
start, a millimetre a level when ticked), each loop is walked once at each
level, no deeper than it, down to the last, without lifting. Between passes,
shapes and islands apart from their outline, it lifts, to the retract height in a new operation
(`linking.retraction = "full"`; a job file that leaves it out has the minimum,
as every other), and plunges onto the next at the plunge feed: it has no ramp.
It cannot be told to keep the tool down: staying down at the surface would
drag the point across the part. It has no Top or Bottom of its own, no stock to
leave, and no Shaft and Holder.

An engraving cuts nothing the model keeps only where the shape is sunk into the
model at least as deep as the V goes. A shape sunk less deep, or a face with
nothing sunk into it, is cut into: the run says where and how far (CC223), and
the finished stock fails the check against the part (CC107). camcraft does
not take the V's cut as meant, as it takes a 2D chamfer's, so model the shape
sunk at least the depth.

```toml
[[setup.operation]]
name = "lettering"
strategy = "engrave"
tool = "vbit-90"
selection = { edges = [
  { model = "plate", index = 40, at = [-20.0, -15.0, 10.0] },
  { model = "plate", index = 41, at = [-15.0, -2.5, 10.0] },
  { model = "plate", index = 42, at = [-25.0, -2.5, 10.0] },
] }
linking = { retraction = "full" }
```

**Tabs** hold what a cut frees: bars of stock left standing between the
models and the waste round them, so a part cut out through the stock stays
put. They are the layout's, not an operation's (`[layout.tabs]`,
[decision 0120](decisions/0120-tabs-on-the-layout.md)), and every operation
of every setup that holds the layout leaves them, so a clearing does not cut
away what the cut-out is to leave.

```toml
[[layout]]
name = "board"

[layout.tabs]
width = 6.0        # across the bar, along the outline
height = 3.0       # above the stock's bottom
spacing = 150.0    # about this far apart round each outline
# shape = "triangular"   # sloped sides at 45°, for a cut that rides over
# openings = true        # tabs round holes and windows through a model too
```

They go round each outline of the models seen from above, as the setup
holds them: evenly, about `spacing` apart and at least two to an outline.
An outline shorter than two tabs' width gets none, and CC260 says so. Each
tab is a bar `width` wide, square to the outline, from half its width
inside the model out until it meets another model or leaves the stock, and
it stands on the lowest stock left where it is when the setup starts, up
to `height` above that: the block's bottom; the faced side a block turned
over rests on; or, where an earlier setup cut round the part part way from
the other side, the web of stock it left, which the cut-out goes through;
`shape = "triangular"` gives its sides a 45° slope, `height` across its
top. Only the models' outer outlines get them unless `openings = true`,
which gives tabs to the holes and windows through a model too, to hold the
slug a cut-out frees.

What an operation does with them depends on how it plans. One that clears
the waste by planning round fixtures (adaptive and 2D adaptive, pocket
clearing, a 2D pocket) goes round them, as it goes round a clamp, and
leaves them standing. Every other operation but a drilling rides over
them: a cutting move over one is lifted to clear it by the tool's radius
round it, stepping up and plunging down at the plunge feed over a
rectangular one, climbing and ramping at 45° over a triangular one; a link
crossing one is raised over it. A drilling's hole through a tab is the
user's to move. CC259 warns where a tab holds less than half its height of
stock in the stock the setup leaves.

**Adaptive clearing** (`strategy = "adaptive"`,
[decision 0007](decisions/0007-adaptive-clearing.md)) cuts Z levels
evenly spaced, the fewest no more than a stepdown apart, so the last is never
a sliver ([decision 0036](decisions/0036-adaptive-levels-order-and-entries.md)),
each cleared by passes steered step by step to hold the width of the cut
the tool takes, square to the way it goes, at the *optimal load*
([decision 0073](decisions/0073-steer-by-the-width-of-cut.md)), which is its
`passes.stepover`
(to start, the width at which its stepdown takes the cross-section of a
full-width cut a quarter of the tool deep, or as deep as its tool's preset
says one may go, no more than `tool_diameter * 0.4`;
[decision 0064](decisions/0064-how-deep-and-how-wide-adaptive-cuts.md)). Passes start beside the block where they can, and go down a helix
(`linking.helix_diameter`: 0.95 × the tool less its corners, no less
than a quarter of the tool) where they cannot, as large as fits where it has no
room but never below half the tool less its corners, nor a quarter of the tool; where not even that fits, they ramp back and
forth along the area's middle at the ramp angle. A fine stepdown
(`passes.fine_stepdown`) adds levels up each slab from its level, as many
as keep each step within it, evenly up to each flat face in it and up to the
level above, so none falls a hair below either; a new operation has one, as deep as its preset says a full-width
cut may go, a quarter of the tool without one, no more than half its
stepdown, so the steps it leaves over a slope for a finish are no taller. A
preset's stepdown is the most its slots and helixes go down a lap
(`linking.ramp_stepdown`); it does not set adaptive's stepdown. A pass that would go round on the spot, on stock too narrow to
take the load from, ends, and stock narrower than the tool is taken in
passes along it, a sliver narrower than the load in one;
`direction` is
`"climb"` (the default), `"conventional"` or `"both-ways"`; `flat_areas` (on by
default) adds a level on each flat face and on each peak, raised by the stock to
leave down.
Between two passes it stays down, straight across what is cleared or round
what still stands, where that way is no longer than the stay-down distance,
or than lifting would go: up to the safe distance over the stock, across and
down again ([decision 0036](decisions/0036-adaptive-levels-order-and-entries.md)).
From a level up to the next above it in a slab, it rises at the feed beside
where the level ended and crosses at the new one the same way. Its other
settings:

- `machine_cavities` (on by default): off, it only cuts from the outside in, and
  leaves the areas it could only go down into, saying how much it left.
- `min_cutting_radius` (none by default): the tightest its centre turns in an
  inside corner. Every sharper corner is blended, leaving stock in it for a
  smaller tool, and nothing narrower than the tool and twice this is cut.
- `order`: `"by-depth"` (the default), each level everywhere before the next
  down, or `"by-area"`, each area a level splits into, such as a pocket, cleared
  all the way down before the next: each slab's level, then its fine and flat
  levels up the wall from the bottom, then the next slab down. A pass is in
  the area most of it is in, so a fine level's terrace round an area is that
  area's; each level comes to an area where the tool last was in it, and
  stays down from there where it can. Climbing only, a ring-shaped area such
  as a channel still lifts to get back round it; `"both-ways"` cuts back
  instead.
- `rest_machining` (off by default): it clears only what the operations before
  it in the setup left, each swept exactly with the tool it was cut with, so it
  waits for them; `ignore_stock_less_than` lets be what they left thinner than
  that. Off, it clears the stock's block as it starts, so after another
  operation it cuts air where that one cleared.
- `min_flat_stepdown` (none by default): with flat areas, a flat face or a peak
  less than this below the level above gets no level of its own, and that much
  is left on it.
- `min_axial_engagement` (none by default): a fine or shallow level cutting less
  depth than this is left out. Every level between two a stepdown apart cuts
  into stock standing up to the upper one, so this is how far below it it is.
- `shallow_areas` (off by default): where the terrace two levels leave between
  them is wider than `max_shallow_stepover` (2 mm), as the tool's centre goes, a
  level is added halfway, then halfway again, until none is, or levels would
  come closer than `min_shallow_stepdown` (0.5 mm). Each added level cuts only
  where its terrace is that wide.
- `slot_clearing` (off by default): a closed area is gone into along a slot the
  tool's width down its middle line, round it where the area is a band round an
  island, ramped a little deeper each lap and then once along it at the level,
  and cleared out from it, in place of the helix
  ([decision 0052](decisions/0052-open-an-area-along-its-middle.md)). Each lap
  goes down no more than `linking.ramp_stepdown`, or a third of the tool's
  diameter where the job gives none, and no steeper than the ramp angle, at the
  ramp feed. **In the slot the tool cuts its full width, a heavier cut than the
  rest of the operation, and the depth a lap is what limits it: try it on scrap
  first.** An area whose middle is no longer than the helix is across, with more
  than one island, or already cut into at its level is gone down a helix as
  without it. `slot_width`, once the slot's width, is read and kept and does
  nothing: the slot is the tool's width.
- `stay_down_level` (100 by default), in percent: how far round what stands
  between a link stays down. 0 stays down only going straight; 100 goes round
  as far as the stay-down distance, or lifting's way, allows.
- `stay_down_clearance` (0 by default): how far a link staying down keeps off the
  stock, but where it leaves one pass and comes to the next.
- `lift_height` (0 by default): how far a link staying down lifts off the level,
  up and down again no steeper than a link may be, and no higher than the
  level above.
- `feed_from_cut` (off by default): each cutting move narrower than the load
  is fed faster, as far as brings the chip a tooth takes back to what a pass
  at the load takes at the feed, and no further: by `g(load) / g(ae)`, where
  `g(a) = 2 √(a/D · (1 − a/D))` under half the tool's diameter `D` and 1 past
  it is chip thinning, `ae` as the steering found the cut at the move's two
  ends and half way, taken as up to half the job's tolerance wider, which is
  how far what the steering counts as cleared may overstate it. And a pass's
  move, or a leg of a way it stays down by, that the steering's own record
  of the stock vouches is in air (the tool's whole circle, grown by that
  half tolerance, meeting no stock along it) goes at the machine's
  fastest feed. Neither goes faster than the machine's `fastest_feed` (below,
  [How a machine moves](#how-a-machine-moves)) nor any axis past its top
  speed. **It needs a machine:** where the machine the setup is generated
  for does not say how it moves, or there is none, every
  feed is as set and the run says so. Moves at the load or
  wider, shallower cuts (depth does not thin the chip), entries, slots, the
  linker's links and moves the record cannot vouch for are at the feed as
  set. It needs no flute count or spindle speed: it is a ratio of chips. A
  raised cut removes no more a minute than a pass at the load
  ([decision 0070](decisions/0070-feed-from-the-cut.md)).

Whatever the settings, a cutting move of adaptive clearing, 3D or 2D, that
takes more than the load along itself is fed slower, at the feed set by the
load over the width it takes, so it removes no more a minute than a pass at
the load: the width is the area the move newly takes out of the level's
record of the stock over its length, read once as the move is made, and
a move no longer than the arc tolerance the record is drawn to is read
together with the moves after it. It only ever lowers a feed and needs no
setting or machine. A pass's steps and the ways along stock narrower than
the tool are read; entries (helixes, slots and ramps, held to a pass's
cross-section by their depth a lap), links and the ways a pass is stayed
down to by are not
([decision 0070](decisions/0070-feed-from-the-cut.md), amended).

```toml
[[setup.operation]]
name = "adaptive"
strategy = "adaptive"
tool = "rough-6-flat"
passes = { stepover = 0.6, stepdown = 12.0, stock_to_leave = { radial = 0.5, axial = 0.5 } }

[[setup.operation]]
name = "rest"
strategy = "adaptive"
tool = "rough-3-flat"
rest_machining = true
ignore_stock_less_than = 0.2
min_cutting_radius = 0.5
order = "by-area"
shallow_areas = true
slot_clearing = true
lift_height = 0.5
passes = { stepover = 0.3, stepdown = 6.0, stock_to_leave = { radial = 0.5, axial = 0.5 } }
```

**2D adaptive clearing** (`strategy = "adaptive-2d"`,
[decision 0024](decisions/0024-chamfer-and-2d-adaptive.md)) clears a 2D
pocket's areas as adaptive clearing clears a level. Its `outline` is a
2D pocket's: the silhouette, or the picked floors, edges and faces, each area to
its own floor, raised by the axial stock to leave, and the tool's centre its
radius and the radial stock to leave inside the outline, so an island is cut
round. Where a picked pocket's outline runs along the edge of the part seen from
above, with nothing of the part beyond it, the pocket is open there:
the tool may go past it, out beyond the stock,
and comes at the pocket from outside. A closed pocket is gone down into by a
helix, or straight with `linking.entry = "plunge"`.

Without multiple depths (off to start), each pocket is one level,
at its floor; with them, each level a whole stepdown from the top and the last what is left,
or evenly with `even_stepdowns = true`. `order = "by-depth"` (the default)
clears the pockets with the same levels together, level by level; `"by-area"`
each pocket all the way down before the next. Its optimal load, `direction`,
`min_cutting_radius`, `slot_clearing`, `stay_down_clearance`,
`lift_height` and `feed_from_cut` are 3D adaptive's;
`stay_down_level` starts at 0, staying down only going straight.
It has no flat areas, fine stepdown, shallow areas, cavities to leave or rest
machining, and no shaft and holder mode; a cone is refused.

```toml
[[setup.operation]]
name = "pockets"
strategy = "adaptive-2d"
tool = "rough-6-flat"
outline = "selection"
selection = { faces = [{ model = "part", index = 9, at = [-20.0, 0.0, 14.0] }] }
passes = { stepover = 2.4, stepdown = 6.0 }
```

**Stock to leave** (`passes.stock_to_leave`) is radial and axial, in
millimetres: `radial` on the walls, `axial` on the floors,
and between the two on a slope. Positive leaves stock for a later operation
to finish; negative cuts past the part, for a looser fit. Beside, it must stay
under the tool's radius; down, in 3D with a ball or bullnose, within its corner
radius (a flat end, or a 2D floor, may go any depth). Every operation has it,
and cuts with as much as its strategy uses: a drill none, a bore and a circular
beside the wall and under the floor, a profile on the
boundary, a slot and a trace on the curve only their floors', a 2D chamfer
and a thread none. New adaptive, 2D adaptive, pocket clearing and 2D pockets start at 0.5 mm
each way (0.2 mm in a metal stock); everything else at none, which is not written. The 3D
strategies grow the tool by it (`camcraft_toolpath::cutter::allowance`); a 2D one moves its
cut out by it and raises its floors by it. The stock is cut by the real
tool, so what is left shows in the simulation, and what was cut past the part
on purpose is not called a gouge.

```toml
passes = { stock_to_leave = { radial = 0.5, axial = 0.25 } }
```

**Smoothing** (`passes.smoothing`, off by default): the
passes' runs of short moves are fitted with arcs, where they lie on a circle in
a plane a three-axis machine cuts arcs in, and with longer lines, none further
than `passes.smoothing_tolerance` (the job's `tolerance` when not given) from
the moves it stands for ([decision 0015](decisions/0015-smoothing.md)). Every
strategy but drilling, bore, circular and thread, whose moves are arcs already, has it. The passes are fitted before they are linked, so
what is simulated and checked is what is written, and the setup is verified to
the job's tolerance and the largest smoothing tolerance together. On a serving
tray, adaptive's program went from 1,307,065 lines to 181,294 and scallop's from
193,295 to 17,260.

The 3D spiral's moves are fitted another way: with arcs and lines that join
tangentially seen from above, so the program has no change of direction
where one piece meets the next
([decision 0051](decisions/0051-one-spiral-that-follows-the-edges.md)).

```toml
passes = { smoothing = true, smoothing_tolerance = 0.01 }
```

Helices are fitted too, about Z: a ramp round a ring is a few `G2`s or `G3`s
falling as they turn.

**Slowing down in corners** (`passes.feed_optimization`, off by default):
cuts are slowed into and out of their sharp corners and round
their tight arcs, where the tool is wrapped in more stock than along the
walls ([decision 0016](decisions/0016-feed-optimisation.md)). A corner turns by
more than `max_directional_change` (degrees, 25); an arc tighter than
`reduced_feed_radius` is slowed along; the cut slows `reduced_feed_distance`
before each and speeds up as far after; and it slows to `reduced_feed` (mm/min).
The radius and distance are a twentieth and a fifth of the tool when not given,
the feed half the cutting feed. With `only_inner_corners` (on unless turned off), only the corners
turning into the stock are slowed, judged from which side of the passes the
stock is on: where they cut both ways, every corner is. Every strategy but
drilling, bore, circular, thread, engrave, adaptive clearing, 3D and 2D, the
3D spiral and the grain finish has it; adaptive holds its load at every step. The 3D spiral's one pass has the stock on one side
round a wall round a hollow and on the other round a boss, while the side is
taken for the whole operation, so round a boss the corners that turn into the
stock would be let be: asked, it slowed into a pointed hollow's corners but
into one of the 37 sharp turns into a notched boss.

```toml
passes = { feed_optimization = { reduced_feed = 600, reduced_feed_distance = 2 } }
```

**Use grain direction** (`passes.use_grain`, off by default) feeds a finish
slower through the stretches it cuts against the stock's grain, where the
fibres rise out of the surface ahead of the edge and can tear
([decision 0097](decisions/0097-cut-by-the-grain.md)). Easing changes
only the feeds: every move goes where it went, a move cut in two on its own line or
arc where its feed changes along it. Every strategy that finishes a
surface has it; the clearings, adaptive, facing, drilling, threads, slots
and engraving do not.

`passes.against_grain_feed` (a percentage above 0, up to 100; 50) is the
feed on the worst stretch, a wall at 60° to the grain cut conventional, as
a share of the cutting feed. A milder stretch slows less: by how strongly
it is against the grain (most from 30° to 80°, deepest at 60°, nothing
under 20°) and by how the tool travels over it, all of the slowing cut
conventional, two thirds up or down a slope, a third climbing. Feeds go in
steps of a twentieth of the cutting feed, and a change over less than a
tenth of the tool is taken into the slower stretch beside it. A move
already slower, at a corner feed optimisation slows or at a ramp's feed,
keeps the slower of the two.

Where the tool says its flutes and the operation its spindle speed, a
stretch is never fed so slow that its chip comes under 0.03 mm, about as
thin as an edge cuts rather than rubs: a rubbing edge burnishes and tears
the fibres it was to cut. Where either is not given, the percentage alone
sets the feed. The 50% is reasoned from the chip, not measured on wood; a
test cut in the stock, the feed asked lowered until the worst corner comes
out clean, says what suits it.

On a contour, a 2D profile or a 2D chamfer it also orders the passes round
walls. Each closed pass starts halfway along a stretch of its wall that runs
with the grain, never at a corner or on end grain; a ramp finish starts each
wall the same way. And at each outside corner where the edge would run out
of end grain onto a long side already cut (with the grain along X and a
clockwise spindle, a block's +X+Y and −X−Y corners), a climbing pass cuts
the corner first, on its own: in from past the corner, along the end a tool
diameter, and a millimetre off the wall, before going round as before. A
contour with no finishing passes cuts each such corner at every level one
after another before its rings. Where there is no room past a corner
(another model, the area's edge, the part) the corner is cut as the pass
goes round. A pass cut conventional already
comes to those corners in that order and cuts nothing first. It costs time:
in the trials a contour of six levels took 11% to 29% longer and a profile
of two levels 15% to 36%.

On a finish set to cut both ways it also chooses which way each stretch
against the grain is cut, so that the edge climbs there and presses the
fibres in rather than lifting them
([decision 0107](decisions/0107-a-finish-cut-both-ways-climbs-against-the-grain.md)).
A ring is cut the way that puts more of its length against the grain
climbing. What a ring or a line would still cut conventional against the
grain is cut on its own, backwards: the tool goes over the stock to the
stretch's far end, comes down as the finish comes down onto any pass, cuts
back over it, and goes back over it to carry on. Each stretch reaches a
tool's radius past its ends, so the leads fall on ground either way would
do. Where turning a whole line lifts fewer times, or as often and goes less
far, the line is turned instead. A strategy's own ramp onto a ring, a ramp
finish's pass down a wall and ground that is conventional either way are
never turned. This covers scallop, contour, ramp, pencil, spiral, morphed
spiral, radial, project and morph set to both ways, and parallel; the flat
finish, the 3D spiral and the grain finish are not turned. It costs lifts:
in the trials a scallop took no longer, lines 7% to 14% longer on a bowl and
an oval and up to 43% on a small dish, and spokes and spirals up to 20%.
A finish set to one way is not changed.

It needs a stock whose `material` gives a `grain` (not a metal), level in
the setup: on without one it changes nothing, and CC255 says so and why.

```toml
passes = { feed = 3000, use_grain = true, against_grain_feed = 60 }
```

**Leads** (`linking.leads`) are how a profile comes onto each ring and goes off
it, in the waste beside it, the same both ways:
down a vertical arc (`vertical`), along a straight (`straight`), and round a level
arc (`radius`, turning `sweep` degrees, 90) onto the ring, tangent to it; and off
it the mirror image, up at the end. Each size is a tenth of the tool's diameter
unless given, and zero leaves that piece out. Every piece is an arc
or a straight line in the program. A level arc that would leave the waste is
tried at half and a quarter the radius; a ring that starts at a corner starts
instead halfway along its longest side, where an arc can join it; a ring with no
room for any goes without, with a warning. A groove on the boundary has none.
A profile has them unless turned off: `leads = false`.

```toml
linking = { leads = { radius = 3.0, sweep = 90.0, straight = 1.0, vertical = 0.6 } }
```

A profile's **entry** (`linking.entry`) is how it goes down into the stock to
start each ring, beside the lead:

- `"helix"`, what a job file that leaves it out has: down a helix in the waste beside where the lead
  starts (or the ring, without one), at the ramp angle, onto the vertical arc's
  top, then once round level, so its circle is cut to
  the depth all round and the next depth's way in cuts nothing on the way. Its circle, as the
  tool's centre goes, is `helix_diameter` across (0.9 × the tool's); where the
  part leaves no room for it, or for one three quarters, half or a quarter the
  size, the tool goes straight down instead.
- `"plunge"`: straight down at the plunge feed onto the vertical arc's top.
  A new profile starts with it.
- `"ramp"`: the ring cut as one spiral: on along the
  lead-in once, the safe distance above the top; down along the ring, in the
  direction it cuts, to the first depth; once round there from where the ramp
  reached it; straight on down to the next depth, and so on; and off along the
  lead-out once, from where the last lap ends. Never up, nor off and on again,
  between depths.

Pocket clearing and a 2D pocket have an entry too, into the first ring of each
level: `"helix"` (the default), down a
helix beside where the ring starts, then once round level; `"ramp"`, along the
ring in the direction it cuts; or `"plunge"`. Pocket clearing's helix is
0.95 × the tool less its corners and no less than a quarter of
the tool, made smaller where the part leaves no room, down to half the tool
less its corners; a 2D pocket's is the same.
Where no helix fits, the ring is ramped along instead, and only where that does not fit either does the tool go
straight down.

Adaptive clearing, 3D and 2D, has an entry too, into what it cannot reach from
the side: `"helix"` (the default) or `"plunge"`. It has no ring to ramp along, so `"ramp"` is refused; but where no helix
of the least size fits, it ramps back and forth along a stretch of the
area's middle, as long as the largest helix goes round in a turn, then once
along it at the level, rather than leave the area. With `slot_clearing` it goes
in along a slot down the area's middle instead, each lap no deeper than
`ramp_stepdown`, or a third of the tool's diameter where the job gives none.

Where going straight down meets no stock, beside the block or over what is
already cut, the tool goes straight down whichever the entry: a helix or a
ramp there would only go round in air.

Neither a helix nor a ramp round a ring goes down more in one lap than the
*maximum depth per lap* (`ramp_stepdown`): the
operation's stepdown, or the tool's diameter without one; the
lesser of that and the ramp angle holds. With a helix or a plunge, from one
depth of a ring to the next the tool stays down: off the ring along the lead,
across to where the next depth's way in starts, and down it.

**Linking** is how the tool moves between cuts, most of it on the app's
*Entry & travel* tab
([decision 0004](decisions/0004-linking-and-entries.md), and for 2D
[decision 0006](decisions/0006-2d-linking-and-arcs.md)). It rapids down to the
*rapid clearance* (`safe_distance`, 2 mm) above the stock under it and feeds from there, and feeds
out of a cut only that far before rapiding. It arrives at the clearance height
above the first cut, and leaves the last at it, raised where it is lower to
the highest the stock stands anywhere as the operation starts and the safe
distance over that: where the tool comes from and goes to is not known, and
it goes across at that height. Between cuts it goes across as its *lift to*
(`retraction`) says: `"minimum"` (the default), the safe distance over the stock under the
way across as the operation found it; `"full"`, the retract height, or higher
where the stock is. With the minimum, a link from a cut over one part of the
setup to a cut over another (copies on a sheet, two models side by side, one
model of several solids apart: the separate pieces of the part's shadow from
above, each place belonging to the one nearest it) lifts, never staying down,
and goes across at the retract height or higher, as the full one does; within
one part, pockets, holes and bosses and all, as before. A link no longer than the *stay-down*
distance is made without lifting, at the cutting feed; the distance
depends on the strategy: 50 mm for parallel and contour
(ramp lifts between its walls, which each start above where the last ended);
twice the tool's diameter for scallop, the 3D spiral and flat; five times for spiral, radial,
morphed spiral, pocket clearing, adaptive clearing and the 2D strategies but
bore, circular and thread, which lift between their passes, slot, twice, trace, which lifts
unless it keeps the tool down, then 50 mm, and a 2D chamfer, which lifts.
Parallel and the other finishing strategies ride over the part: between passes
side by side that run opposite ways, as zigzag passes do, by a
*smooth* transition, a half turn out past their ends as wide as they are apart,
tangent to both (straight on along the shorter first, or after, where one ends
short of the other), wherever the part and the stock leave it room and the
passes are no further apart than the tool is wide; otherwise by the straight
line between them, lifted wherever the part rises above it. Where that line
would fall at the cutting feed further than the cut step, as from one ring to
the next under it down a steep wall, they go off the pass along its lead,
across at that height, and straight down onto the next pass's lead at the
plunge feed, wherever the way across is clear of the part, of the faces
avoided and of the stock. Pocket clearing and the 2D strategies go straight
and level, and a profile down to its ring's next depth, across and down the
same way. Adaptive clearing makes
its own links at the level, across what it has cleared, and up from a level to
the next above it in a slab; it goes
down its own helix, or ramp, into what it cannot reach
from the side, and straight down everywhere else, into what it has cleared.
Parallel and the other finishes over the part (scallop, the 3D spiral,
spiral, radial, morphed spiral, pencil, project and morph) enter and leave each pass along an
arc (the *lead radius*, a tenth of the tool), never ramping:
into each pass they come straight down at the plunge
feed, onto the arc where it is clear of the part and the stock, onto the
pass itself where it is not; a ramp setting a job file still has for one of
them is not read
([decision 0034](decisions/0034-entries-and-order-of-the-finishes-over-the-part.md)).
The arc turns from the pass to the normal of the part where the pass ends or
starts, away from it: straight up off a floor, sideways off a wall, between
the two on a slope, so the tool goes up beside a wall with the lead radius
of room rather than along it. Contour and ramp leave and enter their rings so
too. Where that arc would reach the part, or end in the stock as it
stands, the vertical arc is taken instead, where it fits; the run's line for
the operation says how many leads went off the part and how many went upright
for want of room ([decision 0065](decisions/0065-leads-off-the-part.md)). A
trace's vertical arcs, and a 2D operation's, are upright as before.
Parallel, spiral, radial and morphed spiral cut the nearest pass next
(`linking.reorder`, on); off, in the
order they are laid out, outside in or inside out as `order` says. Scallop
keeps the order its field lays its rings in, and `linking.reorder` is not read
for it ([decision 0035](decisions/0035-scallop-over-every-slope.md)); nor for
the 3D spiral, one pass cut as it is laid out. Where the
operation cuts both ways (parallel always; the others with `direction =
"both-ways"`) an open pass is taken from whichever end is nearer; asked to cut
one way it is cut as laid, unless `linking.allow_reverse = true`. A closed ring is never
turned round. A link from a pass beside a wall, below where the tool would
rest on the part from above, to the next stays down where the tool along the
straight way between them keeps out of the part, as the program's check of
the part asks it of every move, so it may rise from beside a wall onto the
part. Flat finishing ramps along each ring into the stock
(`linking.entry = "ramp"`, what a job file that leaves it out has) or comes
straight down onto it (`"plunge"`, as a new one starts). Pocket clearing and 2D pockets go down a helix into the stock
(their entry, above), and facing ramps along the pass it is about to cut, in
the direction it cuts. Helixes and ramps go down at the *ramp angle*, 2°, at the
*ramp feed* (`linking.ramp_feed`): a new operation's is its plunge feed, a third of the cutting feed;
one a job file leaves out is 60% of the
cutting feed. After the last cut the tool goes up to
the clearance height before the spindle stops. The settings are written only when
changed.

A job's **tools** are its own copies, by name, so a job file is complete in
itself and `camcraft job` cuts what it says with no library. A tool or machine
taken from a library may carry `id`, which library item it is a copy of: the
app makes the job's copy follow that item
([decision 0077](decisions/0077-jobs-follow-their-libraries.md),
[app.md](app.md#what-a-job-follows)). It decides nothing cut or posted, and
is left out of the programs' fingerprints; leaving it out means the copy is
of no library item. The System library's bits have
`system:` and their name.

```toml
[tools.flat-6]
id = "3f9a1c0e7b2d4a58"
kind = "flat"
diameter = 6.0
```

`library_name` is what the library calls the tool, where the job calls its
copy something else (`flat-6-2` for a second `flat-6`). The app sets it, and
only a machine's tool table reads it.

A tool has no number. Its number is what a machine has it loaded as
([Tool numbers on each machine](#tool-numbers-on-each-machine)).

A tool's **presets** (`[[tools.<name>.presets]]`) are named sets of speeds
and feeds that the app copies into an operation; an operation's own values
are what it cuts at, and its `preset` only says where they came from. A
preset may say the `material` it is for, a stock material's `kind`, with a
`grade` for steel (left out, mild): a new operation in the app takes its
tool's preset for its stock's material, and in a metal the tool has none
for, one worked out ([decision 0083](decisions/0083-metals.md#stage-4-as-built)).
`worked_out = true` marks a preset camcraft worked out and no one has
changed since, its `comment` saying from what. `ramp_angle`, in degrees,
over 0 and under 90, is copied into the operation's `linking.ramp_angle`.
Its `stock_to_leave` is copied into the operation's
`passes.stock_to_leave`, and is held as an operation's is with that tool:
less than the tool's radius taken away beside. A `grade` on a preset that does not say it is for steel is refused. A tool may
say its `coating`: `"uncoated"`, `"tin"`, `"ticn"`, `"altin"` (TiAlN or
AlTiN), `"alcrn"`, `"zrn"` or `"dlc"`; it is for the person's records, and
nothing sets a speed or a feed from it. Each is left out by default.

```toml
[tools.quarter-4f]
kind = "flat"
diameter = 6.35
flutes = 4
material = "carbide"
coating = "altin"

[[tools.quarter-4f.presets]]
name = "Mild steel"
material = "steel"
rpm = 1503
feed = 170.0
stepdown = 1.84
stepover = 0.63
ramp_angle = 3.0
```

The tolerance is a job parameter, never a constant: it drives sampling, grid
resolution, STEP tessellation and the gouge threshold alike. A job made in the app
starts at 0.05 mm (0.01 mm once its stock is made a metal before it has an
operation); a file that leaves it out gets 0.01 mm.

### Where a setup's stock starts

A setup starts from fresh blocks of its stocks unless it says otherwise.
`starts_from`, the name of another setup of the job, starts it from what that
setup left of them instead: a bottom setup turned over starts from what the
top one cut, so it is planned and checked against the stock really there
([decision 0079](decisions/0079-material-beneath-the-top.md)).

```toml
[[setup]]
name = "bottom"
starts_from = "top"

[[setup.place]]
layout = "board"
orientation = { z = "-z", x = "+x" }
```

- Left out, the setup starts from fresh blocks, as every setup did before the
  key existed.
- The setup it names runs first, wherever the file lists it; it may itself
  start from another, and a run of one setup runs every setup it starts from
  before it. Otherwise setups run in the file's order.
- Refused: a name that is not one of the job's setups, a setup that starts
  from itself or a chain that comes back round (the error names the setups
  round it), and two setups, one starting from the other, that do not hold
  the same layouts, each as many times: a setup can start only from what was
  cut out of its own layouts' blocks. Where they are held at several
  places, the first place of a layout here continues the first place of
  that layout there, the second the second, and so on, whatever their
  positions and ways up.
- In the app, the setup's panel sets it under **Starts from**, offering only
  the setups the job takes. Renaming a setup in the app renames it wherever a
  setup starts from it; removing it starts those setups from fresh blocks,
  and the log says which.

How the stock is carried:

- The setup starts from its own fresh blocks with everything taken away that
  each setup it starts from removed, the one it names and every one that one
  starts from, each as it ran, turned into this setup's frame. Its first
  picture in playback is that stock, and every operation is planned,
  simulated and checked against it.
- Each setup a run starts from is run for the same machine, where it is cut
  on that machine too; else for its own first machine.
- What an earlier setup removed at one of its places is carried to the
  place here that continues it, turned from that place's frame into this
  one's: each place starts from what was cut at it.
- The stock is laid on a grid that lines up with the grid of the setup it
  names, as its first place is turned here: the same columns, turned, at
  that setup's spacing or a whole fraction of it, so a floor that setup cut
  is carried exactly, not smeared between columns. The other places are read
  between that grid's columns, as below. Where no such grid is as fine as
  this setup needs, or the
  grid would grow past the most cells a stock is given, the setup keeps its
  own grid, and what was cut is read between the earlier columns, the
  stock kept wherever any of them still had it: never less than was
  really there.
- What a setup removed is carried only within its own blocks and down to its
  own floor: nothing outside them is taken away. A grid reaches up to one of
  its columns past a block's edge; a column there takes what was left at the
  nearest point of the block, so where the earlier setup cut the block's edge
  away, no wall stands past it.
- The blocks are their layout's, so they are the same in both setups,
  whatever each machines. A block's margins are in the parts' heights, so a
  setup turned over has the same block.
- A run of a setup that sets `starts_from` without the stock it starts
  from is refused, saying which setup's it was not given; it never runs from
  fresh blocks.
- So is a run of one that starts from a setup with none of its operations
  turned on, directly or further down a chain: that setup has nothing to
  generate, so there is nothing to start from. The job itself is not
  refused, and every other setup of it can be generated; the app says the
  setup cannot be generated and why, where it would otherwise wait.
- The setup passes CC116 only if every setup it starts from passed its own
  checks.
- The setup is laid out on the stock as it stands
  ([decision 0108](decisions/0108-the-stock-as-it-stands.md)): each block
  is the box round what the setups it starts from left of it, turned into
  this setup's frame, so a block faced on top and turned over is as thick
  as it was left and rests on its faced side. Its work zero on the stock's
  box, `stock-top` and `stock-bottom`, the fixtures' table, CC256, the
  stock's box the command line's report and picture give, and the box the
  app draws are all measured on it. A face within the job's tolerance of
  the block as bought is taken to be there. The app lays the setup out on
  what the run of the setup it starts from left, for the machine it shows;
  until there is one, on the block as bought, and a run lays it out again.
  A change to any setup it starts from makes every operation of it again,
  since its heights and zero can move with what is left.
- Pocket clearing and adaptive clearing know the stock taken from the
  other side: a level clears only where stock stands between it and the
  level above it, so a level under a pocket the other side cut, or in a hole
  it cut through, is not cut. The other operations plan over the tops as
  before, and may still cut through air where an earlier setup already cut,
  though the simulation and the checks know it is air (a rapid through it is
  not CC106).
- What the analysis reads of each cut, its depth and so the chip and the
  load, and the skin left on the part, count only the stock that stands,
  not the air beneath a top.

### Cutting tool by tool

A setup's operations are cut in the order they are listed. `group_by_tool =
true` cuts them tool by tool where the order does not matter, so a tool
that comes back later in the list is changed to once
([decision 0122](decisions/0122-group-operations-by-tool.md)).

```toml
[[setup]]
name = "top"
group_by_tool = true
```

- Left out, or `false`, the operations are cut as listed, as every setup's
  were before the key existed.
- Each tool's operations keep the order they are listed in, and nothing
  moves to another setup.
- An operation stays after another where it reads the stock the other
  leaves, or where the two may cut in the same place seen from above: the
  cells its passes cross, grown by twice the tool's radius and a millimetre
  for what linking adds, and every place they close round, as a part cut
  free is. Rest machining (pocket clearing, adaptive clearing with
  `rest_machining`) and an operation whose passes cannot be worked out
  stay among every operation that cuts. One turned off moves freely.
- Of the operations that may come next, the first listed of the tool in
  the spindle comes next; where none may, the first listed of any. The order
  is kept only where it changes tools fewer times than the order listed.
- Where it moves any, the run notes CC262, and its results, the checks, the
  report and the programs list the operations in the order cut. The stock
  it leaves is the stock the order listed leaves.

### Locating a block turned over

A setup that starts from another and turns the block over says how it is
lined up with where the block was, under `locate`
([decision 0125](decisions/0125-locating-a-block-turned-over.md)). Left
out, it is by the edges: the block is touched off as for any setup, at the
work zero its `origin` says. On dowel pins, the setup it starts from bores
two holes through the block and into the spoilboard, and the block is
turned over onto two pins put in them:

```toml
[[setup]]
name = "bottom"
starts_from = "top"

[[setup.place]]
layout = "board"
orientation = { z = "-z", x = "+x" }

[setup.locate]
by = "pins"
pin = 6.0
fit = 0.1
into_spoilboard = 6.0
```

- `by`: `"edges"`, the default, or `"pins"`. Only `"pins"` takes the keys
  below; each is in millimetres, as every number a job file holds.
- `pin`, the pins' diameter: from 1 to 50 mm, 6 when left out. The app
  offers the common sizes, 6, 8 and 10 mm and 1/4, 5/16 and 3/8 in,
  each said in the job's unit; a file may give any.
- `fit`, how much wider than a pin its holes are bored, so it goes in by
  hand: from 0 to 2 mm, 0.1 when left out.
- `into_spoilboard`, how far the holes go below the block into the
  spoilboard, so the pins stand in it while the block is turned: from 0 to
  100 mm, 6 when left out. Through a common 19 mm board that is 25 mm in
  all, what a common 6 mm or 1/4 in end mill's flutes reach.
- In a job in inches the app starts them at 1/4 in, four thousandths and
  1/4 in, written in millimetres.
- Refused: pins on a setup that starts from fresh stock, or from a setup
  that itself starts from another's stock; a setup or the setup it starts
  from holding its layout at more than one place, or a layout with more
  than one stock; and a turn that is not end over end about X or Y, as
  `{ z = "-z", x = "+x" }` (about X) or `{ z = "-z", x = "-x" }` (about
  Y) are. Each refusal says which it is.

The holes are an operation of the setup that starts the block, first in its
order, a bore whose `locates` names the setup located on them:

```toml
[[setup.operation]]
name = "Pin holes"
strategy = "bore"
tool = "flat-6"
locates = "bottom"
```

The app adds it when the setup is set on pins and keeps it so: it deletes it
when the setup goes back to the edges, is deleted or starts from another,
and takes it out of the programs then; it adds it to every program
that lists that setup's operations. Deleting it in the app locates the
setup by the edges. A file written by hand must have it; a setup on pins
whose setup has none is refused, saying so. Its tool is one of that setup's
own: the widest flat or bull-nose end mill its other operations name that
is wider than half the hole and narrower than it, with the feeds and speed
of the first operation that uses it; with none, the job is refused, saying
which tool would do. It bores down a helix 1 mm a turn, without leads, and
picks nothing: where the holes go, how wide and how deep are worked out
when the setup is laid out, from the pins, so they never fall behind:

- They go on the line the block turns about, through the middle of the
  block along the setup's X for a turn about X, or its Y for one about Y.
  Turned about it, the block covers the same ground, and a point on it
  comes down where it was, so the holes are over the same two holes after.
- Each is at least its radius and 3 mm inside the block's ends, and its
  radius, the reach of the widest tool either setup cuts with and 2 mm from
  every model of the layout, seen from above. Of the places left, the two
  nearest the ends, as far apart as they can be, so a pin's play turns the
  block as little as it can. They must be four holes' widths apart at the
  least; where there is no such room, the operation cuts nothing and CC122
  fails the setup.
- They go from the top of the block through it, and `into_spoilboard`
  below it; CC256 does not warn of that.
- Cut tool by tool (`group_by_tool`, [Cutting tool by
  tool](#cutting-tool-by-tool)), the holes, listed first and depending on
  nothing, are cut first; moved down the list, they are grouped as any
  other operation.
- The toolpaths of the setup located on them do not keep clear of the pins,
  and the simulation does not show them: how high a pin stands is not
  known. CC265 warns of each operation that cuts over one and gives the
  lowest Z it goes to there. Every pin must stand lower than that.
- The setup located on them has its work zero's X and Y where the two
  pins put the block: where its `origin` would put them on the block, as
  the setup that bored them has the block, turned about the line. So only
  its Z is touched off. Its Z, its fixtures and its stock are its own.

### Fixtures

A setup may list its fixtures: the clamps, screws, fences, vises and jigs
standing on the table while it is cut, neither part nor stock
([decision 0080](decisions/0080-fixtures.md)). Each is the setup's own,
placed where it stands on the machine in that setup: clamps moved for a
second cut are another setup, which may start from what the first left
([above](#where-a-setups-stock-starts)).

Every operation is planned round the setup's fixtures, and every move of
every program is checked against each fixture's clearance (CC117, below): a
clamp in the way of a cut, or of the tool's shank, holder or the spindle's
nose as it cuts, fails the program, and it is not posted. What each
operation does near a fixture:

- **Adaptive clearing, pocket clearing, contour, ramp and flat finishing, a
  2D pocket and 2D adaptive clearing go round it**: their passes are planned
  in the room the fixture leaves, as below.
- **Profile, facing, trace, a chamfer along an edge, and the parallel,
  scallop, pencil, 3D spiral, spiral, radial, morphed spiral, project and
  morph finishes and grain finish leave out what of their passes would come
  within a clearance**: each pass is cut where the tool would come within it,
  asked exactly as CC117 asks it, and the pieces either side are joined as
  any pass the operation leaves out a stretch of, lifting over the fixture
  if the link between them would come within its clearance. A profile round
  a part whose outline a clamp stands on is cut but for where the clamp is,
  at every level; what is left there can be cut by another setup, with the
  clamp moved.
- **Drilling, bore, circular, thread, slot, engraving and a chamfer round a
  hole cut each feature whole or not at all**: a hole, a slot or a shape the
  tool cannot cut without coming within a clearance is left uncut, and the
  rest are cut as they would be. Half a hole or half a thread is no use.

What a fixture made an operation leave is said, as a note, in CC249: which
fixtures, how many millimetres of passes were left out within their
clearance, which holes or features were not cut and where, and for the
clearings which fixtures they went round. What is left there stands in the
simulation and in CC206, the stock left on the part, as anything else
left does.

How the clearings go round: at each level, the tool's centre keeps out of
each fixture's footprint grown by the tool's radius there and the
clearance, and its shank, holder and nose keep the clearance as CC117 asks,
so a tall clamp keeps a short tool's lowest levels further off than its
highest, where the holder is above the clamp. A box or a cylinder is a
column to the table; a model is met from above, so the tool clears the
stock over a vise's jaws down to their clearance and goes between them. The
passes are planned round the fixture, not cut off after: what is left
beside it is only what the tool cannot reach, the fixture's outline grown by
the tool and the clearance, and the corners a round tool leaves. The part's
heights, its floors, the stock left on it and what larger tools left are the
part's alone; a fixture is never taken for part. No finishing pass is laid
along a fixture: contour and ramp leave out the stretches of their passes
within a clearance, a ramp's wall that a fixture breaks is cut level by
level, flat finishing leaves the floor within a clearance, and a 2D
pocket's finishing passes are its walls' alone, those a fixture breaks cut
as the stretches outside it, while its clearing goes up to the fixture's
clearance.

How the moves between cuts keep clear: a link goes across over any fixture
in its way, at its top and clearance, even above the operation's clearance
height, as high as the fixture asks; a link that would stay down, a lead, a
helix or a ramp that would come within a clearance is not made, and the
tool lifts instead. Each operation's program comes to its first cut, leaves
its last and changes tools no lower than every fixture's top and its
clearance, whichever is higher of that and its clearance height, since
where it crosses to and from there is not known; a drilling cycle crosses
between holes there too. Nothing knows yet how high the machine can lift:
a fixture taller than the machine can clear is not found until it is run.
The links are planned with the cutter, its shank and its holder; the
spindle's nose is planned round only where the operation keeps the rest of
the tool clear of the stock (`passes.holder`) or reads the machine's
speeds, as the paths read the machine nowhere else (decision 0070). CC117
checks the nose either way.

How a move is checked against a fixture (CC117): the tool is kept the
fixture's clearance from it, all round, less the job's tolerance and the
operation's smoothing tolerance, as the part check takes the tolerance off.
The tool is the cutter and the rest of it above its flutes, its shank, its
holder, and the spindle's nose where the machine gives one,
with the lengths the holder check assumes where the tool gives none (CC216
says which were assumed, CC217 that nothing holds the tool to check). A box
or a cylinder is a column from its top down to the table; a model is its
mesh, met from above, so a gap between a vise's jaws wider than the tool and
twice the clearance can be gone down. Every move is asked: cuts, plunges,
leads, links and rapids. A program's first move comes from wherever the
machine was and its last goes on to wherever it goes next, across at its
height, so both must be no lower than every fixture's top and its clearance
above it.

```toml
[[setup.fixture]]
name = "left clamp"
shape = "box"
size = [40.0, 25.0]
angle = 15.0
x = { from = "min", offset = -10.0 }
y = { from = "at", coordinate = 30.0 }
top = { ref = "stock-top", offset = 18.0 }

[[setup.fixture]]
name = "screw"
shape = "cylinder"
diameter = 12.0
x = { from = "max", offset = 15.0 }
y = { from = "center" }
top = { ref = "stock-top", offset = 6.0 }
clearance = 3.0

[[setup.fixture]]
name = "vise"
shape = "model"
model = "vise"
```

- `name`, each fixture's own within the setup, so that what is said of it
  can say which.
- `shape`, one of:
  - `"box"`: `size`, its length along X and Y in millimetres, each above
    zero, and `angle`, how far it is turned about Z about its middle, in
    degrees, counter-clockwise seen from above (0 when left out);
  - `"cylinder"`: `diameter`, above zero. It is held as a many-sided post
    drawn round its circle, never inside it, and no more than the job's
    tolerance outside it;
  - `"model"`: `model`, one of the job's models, and its own `transform`,
    where it stands on the bed: in the setup's frame as the part sits on the
    machine, from the origin of the layout as the setup turns it, before
    work zero is taken. Left out, the fixture stands as its file has it,
    whatever way up the setup is. It keeps its own shape, so a part between
    a vise's jaws can be reached between them. It stands apart from any part
    of the same model, so a model may be both a part and a fixture: a part
    cut in one setup can hold the next. Until format 4 such a fixture stood
    where its model's transform put it, turned with the setup; a job read
    from then is given the transform that keeps it there.
- `x` and `y`, for a box or a cylinder: where the middle of its footprint is
  along the setup's X and Y, as the part sits on the machine. `{ from =
  "center" }` is halfway along the box round the setup's stock blocks;
  `{ from = "min", offset = d }` is `d` beyond that box's low side, the left
  for X and the front for Y, less than zero inside it; `{ from = "max",
  offset = d }` is `d` beyond its high side, the right or the back; and
  `{ from = "at", coordinate = c }` is at `c` from the work zero, the
  coordinate the controller reads.
- `top`, for a box or a cylinder: how high it stands, a height as an
  operation's are, measured from `stock-top`, `stock-bottom`, `model-top`,
  `model-bottom` or, with `absolute`, from the work zero; never from the
  `selection`, which only an operation has. A box or a cylinder stands from
  the table, the bottom of the setup's stock, up to its top: a clamp's arm
  reaching over the stock is entered as the ground it covers. A top that is
  not above the table is refused when the setup is laid out.
- `clearance`, how near any move is to come to it, in millimetres, sideways
  and above: 5 mm when left out, and at least zero.

A setup may also say that its stock is held down from below while it is
cut: on a vacuum table, with double-sided tape or glue, or by screws through
it into the spoilboard. Nothing need be measured: it is one switch, off by
default, and on the setup's Fixtures tab in the app.

```toml
[[setup]]
name = "cut out"
held_from_below = true
```

With it off, a model is held only by the stock round it, by its layout's
tabs and by the setup's fixtures, and an operation that cuts a model loose
from all of them fails CC121. With it on, that is a note, saying the part
relies on the hold from below ([decision 0123](decisions/0123-workholding-checks.md)).
It changes no program, and the run need not be made again for it.

Every number is in millimetres or degrees, whatever the job's `unit`, as
every number a job file holds; fixtures take no formulas yet. `x`, `y`,
`size` or `diameter`, and `top` have no default: a fixture says where it
stands and how high.

What else follows a fixture: a changed fixture puts the setup's run in the
app and its programs out of date, as any change to the setup does, and a
fixture's model file is among what a program's record of what it wrote
holds. A model renamed is renamed in its fixtures; removed, every fixture
that is it goes with it, and the app's log says which. In the app they are
listed on the setup's Parts tab, where a box or a cylinder can be placed by
clicking on the stock, and drawn in the view with their clearances
([app.md](app.md)).

### Expressions

A setting can be worked out from an expression, a formula, kept under
`expressions` with the setting's place in the file as its key. An operation
keeps them, and so do a stock (a sheet too), a model, a layout's model
(`[[layout.part]]`) and a setup:

```toml
[[layout.stock]]
name = "blank"
kind = "fixed-box"
size = [114.3, 88.9, 38.1]
x = { from = "center" }
y = { from = "center" }
z = { from = "max", offset = 19.05 }
expressions = { "size.2" = "stock_height", "z.offset" = "stock_height - target_height" }

[setup.operation.expressions]
"passes.stepover" = "tool_diameter * 0.4"
"passes.stepdown" = "Math.min(tool_fluteLength * 0.75; tool_diameter * 2.5)"
"heights.bottom.offset" = "-target_height"
```

A stock's are of its shape (its size, margins, placing, a sheet's corner,
spacing and border), not of its material; a model's are its box and its
`body`; a layout's model's its `transform`, and on a sheet its `copies` and
`turns.step`; a setup's its work zero (`origin.offset.2`). A tool,
a machine and a material keep none, nor does the job's tolerance.

The setting still holds the number, so the file reads the same without them;
every one is worked out again when the job is read and whenever what it reads
changes, a new tool above all. Every formula reads the job's
[variables](#variables) by name, and `tolerance`. An operation's reads its
tool and its own settings too: `tool_diameter`,
`tool_cornerRadius`, `tool_fluteLength` (two diameters where the tool gives
none), `tool_shoulderLength`, `tool_shaftDiameter`, `tool_overallLength`,
`tool_taperAngle`, `tool_numberOfFlutes`, a thread mill's `tool_threadPitch`
and `tool_threadProfileAngle`, `tool_type` (`'flat end mill'`,
`'ball end mill'`, `'bull nose end mill'`, `'chamfer mill'`, `'drill'`,
`'thread mill'`), `tool_spindleSpeed`, `tool_feedCutting`, `tool_feedPlunge`,
`stepover`, `optimalLoad`, `maximumStepdown`, `stockToLeave`,
`axialStockToLeave` and `safeDistance`. An operation's formulas that read
nothing of the tool are worked out with no tool chosen; those that do wait
for one. There are `+ - * / ^`, comparisons, `&& || !`, `a ? b : c`, and
`Math.min`, `Math.max`, `Math.abs`, `Math.sqrt`, `Math.floor`, `Math.ceil`,
`Math.round`, `Math.floorto`, `Math.ceilto`, `Math.roundto` and the
trigonometric functions, in radians (`tool_taperAngle` is in degrees:
`Math.sin(tool_taperAngle * Math.PI / 180)`), their arguments split by `;` or `,`. Expressions read
the settings as they stand, and are worked out in turns until none changes, so
one may read what another sets. An expression that cannot be worked out, or
that reads a variable that cannot be, stops the setup it belongs to (that of
a model it machines, a model or a stock of a layout it holds, the setup's
own, or an operation of it that runs) from running, and says whose it is
and why.

**Units.** A number may take a length unit (`2mm`, `0.1in`, `1cm`, `1m`,
`1ft`), and is then a length. A number without one is bare, and is read in
the **job's unit**, `unit = "mm"` or `unit = "inch"` at the top of the file,
millimetres where it says none: a bare number added to, taken from or compared
with a length is that many of the job's unit, and a bare number put into a
setting that is a length is in the job's unit, into a feed the job's unit a
minute. A length is what it is. Into anything else, an angle in degrees, a
count, a speed, a number is what it is, a length its millimetres. What divides
by a length is refused in a length or a feed, and says what to write instead.
So `3/4in` is refused in a length: the unit belongs to the number it is
written on, and three over four inches is no length. Three quarters of an inch
is `3/4 * 1in` ([decision
0143](decisions/0143-a-length-is-not-one-over-a-length.md)). A tool's sizes, the tolerance, an
operation's lengths and its feeds are lengths when read; a speed, a count or
an angle is bare. A length times or over a bare number is a length, a length
over a length is bare, a length times a length is an area, and an area over a
length a length again. So in a job in inches, with `stock_height = 1.5` and
`target_height = 0.75`, `(stock_height - 1.2) / 2` put into a stepdown is
0.15 in, `stock_height - 6mm` an inch and a half less 6 mm, and
`stock_height / target_height` put into a count 2. The unit is only how a
formula's numbers are read: every number the file holds is in millimetres,
mm/min and degrees, whatever it says. In a job in millimetres a bare number is
millimetres, as it always was
([decision 0078](decisions/0078-variables-and-the-jobs-unit.md)).

**Changing the job's unit** keeps what every formula and variable comes to
(`Job::change_unit`). Wherever a bare amount was read in the old unit, the
old unit is written in: a number without a unit gets it (`stock_height - 6`
becomes `stock_height - 6mm`), through `+`, `-`, a minus sign, `Math.min`,
`Math.max`, `Math.abs` and both branches of `? :`; through a quotient into
what is divided (`(stock_height - 1.2) / 2` becomes `(stock_height - 1.2mm) /
2`), and through a product into the side that is not numbers alone where the
other is (`stock_height * 0.5`); anything else bare there, a product of two
sides that read names, a rounding, a value a setting gives, is multiplied by
it (`(a * b) * 1mm`); and a length rounded to a whole number of the job's
unit is rounded to a whole number of the old one (`Math.floor(tool_diameter
/ 1mm) * 1mm`). A variable given as a number becomes a length (`38` becomes
`"38mm"`) where every reading of it, followed through other variables, wants
it as one; where some do and some do not it stays a number and those that do
read it `stock_height * 1mm`; where none does it is left as it is. A formula
that reads nothing in the job's unit is not touched, so a job with no such
formula has its unit changed and nothing else. Every formula and variable is
worked out before and after: each must come to the same, to a billionth, and
each setting's formula must put the same number into it, to the ninth place
a setting keeps. If any would not, the unit is not changed, and what would
have moved is said. A formula that could not be worked out before is written
by the same rule and said to be unchecked.

### Variables

A job's variables are names given a number or a formula, read by name in any
of its formulas:

```toml
unit = "inch"

[variables]
x = 4
y = 3
stock_height = 1.5
target_height = 0.75
depth = "(stock_height - 1.2) / 2"
```

A name starts with a letter or `_` and has only letters, digits and `_`; it
may not be a name an operation's formula reads (`tool_diameter`, `stepover`
and the rest above), `true`, `false`, `PI`, `Math`, or a unit (`mm`, `cm`,
`m`, `in`, `ft`). A number given alone is bare, so in the job's unit where it
meets a length or goes into one; one written `1.5in` is a length. A variable's
formula reads other variables and `tolerance`, never a tool or an operation,
to which it does not belong. The variables are worked out first, each after
those it reads. A loop of them reading each other cannot be worked out, and
each in it says which variables are in it; a formula that reads a variable
that cannot be worked out is a fault too, saying so, and its setting keeps the
number it last came to. A variable that nothing reads stops nothing.

In the app the variables are the first root of the tree, edited in a table of
their own, and a formula is typed straight into any number field of a stock,
a model, a part, a setup or an operation ([the app](app.md#variables)). A
job made new in the app takes the unit the app shows; one opened keeps its
own.

### What new things start at in inches

In a job in inches (`unit = "inch"`), what the app makes starts at round inch
values, not at the millimetre values turned into inches: a new box is 12 by 6
by 1 inches, not 11.811 by 5.906 by 0.984. The app writes these values into
the job as it writes any value you set. Its panels show them as defaults: not
as changed, and Reset goes back to them. In a job in millimetres nothing
differs.

These are only what new things start at. A job file that leaves a setting
out still means the millimetre default, whatever its unit: a job written by
hand in inches that gives no retract height has 5 mm, not 0.2 in. Changing a
job's unit changes no value in it, so a value that started in the old unit
may then show as changed.

Each inch value is the one a person working in inches would type, near the
millimetre one. What keeps the tool clear of the stock or a clamp rounds up,
never down; what limits a cut rounds to the nearer value. Ratios, counts,
angles and whatever is worked out from the tool or the stock are the same in
either unit, and are not listed. The values are kept in
`crates/camcraft-job/src/starting.rs`, and a test holds this table to
them:

<!-- starting values: begin -->
| Of | Setting | Millimetres | Inches |
|---|---|---|---|
| Job | Tolerance | 0.05 mm | 0.002 in |
| Job | Tolerance, with a stock of metal | 0.01 mm | 0.0004 in |
| Model | Box, X by Y by Z | 300 x 150 x 25 mm | 12 x 6 x 1 in |
| Model | Cylinder, diameter by height | 50 x 50 mm | 2 x 2 in |
| Model | Tube, outer by inner diameter by height | 50 x 30 x 50 mm | 2 x 1.25 x 2 in |
| Model | Cone, foot by top diameter by height | 50 x 0 x 50 mm | 2 x 0 x 2 in |
| Model | Sphere, diameter | 50 mm | 2 in |
| Model | Dome, diameter | 50 mm | 2 in |
| Model | Wedge, length by width by height | 100 x 50 x 25 mm | 4 x 2 x 1 in |
| Model | Gap beside a copy, or a place added | 10 mm | 0.5 in |
| Model | Gap between a repeated model's copies | 10 mm | 0.5 in |
| Model | A copy's or place's position rounded up to | 1 mm | 0.0625 in |
| Stock | Margin round its models, X by Y by top | 25 x 25 x 2 mm | 1 x 1 x 0.08 in |
| Stock | Fixed box before its models load | 100 x 100 x 25 mm | 4 x 4 x 1 in |
| Stock | Sheet, X by Y by Z | 2440 x 1220 x 18 mm | 96 x 48 x 0.75 in |
| Stock | Sheet spacing between parts | 10 mm | 0.5 in |
| Stock | Sheet border | 10 mm | 0.5 in |
| Layout | Tabs, width by height by spacing | 6 x 3 x 150 mm | 0.25 x 0.125 x 6 in |
| Clamp | Clearance | 5 mm | 0.2 in |
| Clamp | Box clamp, X by Y | 50 x 25 mm | 2 x 1 in |
| Clamp | Round clamp, diameter | 25 mm | 1 in |
| Clamp | Height above the stock's top | 25 mm | 1 in |
| Operation | Clearance height | 15 mm | 0.6 in |
| Operation | Retract height | 5 mm | 0.2 in |
| Operation | Stepover, where no formula gives it | 1 mm | 0.04 in |
| Operation | Stepdown of a contour, ramp, circular, slot, trace or engraving | 1 mm | 0.04 in |
| Operation | Stepdown of other levels, where no formula gives it | 2 mm | 0.08 in |
| Operation | Cutting feed | 1200 mm/min | 50 in/min |
| Operation | Plunge feed | 300 mm/min | 12 in/min |
| Operation | Retract feed | 1500 mm/min | 60 in/min |
| Operation | Maximum cut step | 0.5 mm | 0.02 in |
| Operation | Stock to leave, roughing | 0.5 mm | 0.02 in |
| Operation | Stock to leave, roughing in metal | 0.2 mm | 0.01 in |
| Operation | Shank clearance | 1 mm | 0.04 in |
| Operation | Holder clearance | 5 mm | 0.2 in |
| Operation | Rapid clearance | 2 mm | 0.08 in |
| Operation | Adaptive stay-down lift | 0.2 mm | 0.01 in |
| Operation | Adaptive closest extra levels | 0.5 mm | 0.02 in |
| Operation | Adaptive widest terrace | 2 mm | 0.08 in |
| Operation | Pocket clearing's shortest ring | 3 mm | 0.125 in |
| Operation | Drilling's peck, when ticked | 2 mm | 0.08 in |
| Operation | Drilling's break-through | 1 mm | 0.04 in |
| Operation | Bore pitch | 1 mm | 0.04 in |
| Operation | Thread pitch | 1 mm | 0.05 in |
| Operation | Slot ramp's start above Top | 2.5 mm | 0.1 in |
| Operation | Chamfer tip offset | 1 mm | 0.04 in |
| Tool | Diameter | 6 mm | 0.25 in |
| Tool | Thread mill pitch | 1 mm | 0.05 in |
| Machine | Fastest feed, when ticked | 5000 mm/min | 200 in/min |
<!-- starting values: end -->

### Format

A job file says which format it is written in, `version = 9`. What a file of a
format means never changes: what it says and, for every setting it leaves out,
the default that format gives it
([decision 0047](decisions/0047-a-saved-job-keeps-its-meaning.md)). Leaving a
setting out is how a job is written by hand, and how the app saves one, which
writes a setting only when it is not its default; either way it means *this
format's* default, never a later camcraft's.

So the defaults are part of the format. Format 9's are recorded in
`crates/camcraft-job/job-defaults/version-9.txt`, and those of formats 8 to
1 are kept in `version-8.txt` to `version-1.txt`: what
the least a file may say of each thing reads as, every setting of it, each
strategy's own among them. A test holds the code to the record, so a default cannot change, nor a
setting be added with one, without saying what files already written mean by
it. A change that makes an old file cut otherwise (a default changed, a key
renamed, or a setting added whose default cuts otherwise than files did
without it) is a new format. A default that is not a value but is worked out
as the job runs, from the tool, the strategy or another setting (the ramp
feed, 60% of the cutting feed; leads a tenth of the tool), is code, and the
record holds only that it was left out: the decision lists them.

A file of an older format is read as this build's one format at a time, each
step reading a file of one format as the next: where a default changed, it
writes the old one wherever the file leaves it out, so the file cuts as it
did; where a key was renamed or moved, it moves it. Reading it does not change
the file: the app and `camcraft job` say it was read from its format, and it
is written in this build's when it is saved, or when `camcraft job --post`
records in it what it wrote. A file of a format newer than this build is
refused, naming both: open it with a newer camcraft.
`crates/camcraft-job/src/migrate.rs` says how a step is written.

Format 2 took what was a particular machine's out of the setups into NC
programs ([decision 0075](decisions/0075-nc-programs.md)). A format-1 file's
setups said their `post` (`masso` where left out), `wcs` (54), `programs`
(one per operation where left out) and `machine` (none); read as format 2,
they become NC programs, one for each different post, machine and `programs`
among them, in the order the first setup of each comes in, each named after
its post (a profile file by its name alone; a second of the same name
numbered, `masso 2`), listing its setups with their work offsets, their files
named after them, writing them as `programs` said, into the job file's
folder. Every program a format-1 file posted is posted again under the same
name, byte for byte.

Format 3 made the post the machine's
([decision 0081](decisions/0081-the-post-is-the-machines.md)). A format-2
file's NC programs said their `post` (`masso` where left out) and named a
machine or none; read as format 3, each NC program's post goes to its machine.
One that names a machine gives it its post, unless another NC program on that
machine posts otherwise: then it is put on a copy of the machine named after
both, `router (grbl)`, which carries its post. One that names no machine is
put on a machine the job gains, named after its post (`masso`, `grbl`, `mine`
for `mine.toml`; numbered where the name is taken), which says nothing but
its post. NC programs that would share a machine and a post share one. A
machine keeps the library machine it names (`id`) only where it posts
`masso`, as every library machine saved before format 3 does. Every program a
format-2 file posted is posted again byte for byte, and one recorded as posted
still reads as posted, but for an NC program put on a copy of its machine,
which reads out of date once.

Format 3 also reads finishing passes (`passes.finishing`) on a contour and
on a 2D profile, where format 2 read them only on a 2D pocket. A format-2
contour or profile that had the table, which did nothing there, is read
without it, and cuts as it did.

Format 4 made a job of layouts ([decision 0091](decisions/0091-layouts.md)).
A model is a shape: it lost its `transform`, and the formulas of it. The
job's stocks went into layouts (`[[layout]]`, each with a `name`): a layout
has its stocks (`[[layout.stock]]`, whose `models` name models laid in it)
and the models laid in it (`[[layout.part]]`: `model`, `transform` and the
formulas of it, and for one a sheet lays, `sheet`, `copies` and `turns`). A
sheet no longer lists its `parts`, and what was a sheet part's `rotation` is
its `turns`. A
setup lost its `stocks` and its `orientation`: it holds layouts at places
(`[[setup.place]]`: `layout`, `orientation` and `position`), and its
`models`, where given, names which of their models it machines. A model
fixture has a `transform` of its own, on the bed. A format-3 file is read
as format 4 by the step [A job file](#a-job-file) describes: setups that
cut the same blocks become one layout, each setup holding it at one place
the way up it was, and a model used as a fixture takes its model's
transform as the fixture's own, turned by the setup's way up. The step
keeps every part and block where it stood and every operation as it was.
A program recorded as posted reads as needing to be posted again, once,
since the record is now taken of the job's new shape; posting it again
writes the same program, but where the setup cuts blocks that stand apart,
which are now cut one after another.

Format 5 made a scallop climb where it leaves its `direction` out
([decision 0096](decisions/0096-scallop-climbs-unless-asked.md)); until
then it cut both ways. Read as format 5, every scallop of a format-4 file
that leaves its direction out is given `direction = "both-ways"`, so it
cuts as it did, and says so when it is saved. A program recorded as posted
from a setup with a scallop that left its direction out or asked to climb
reads as needing to be posted again, once, that scallop named as changed,
since the record is taken of the job as this format writes it; posting it
again writes the same program for the first, and for a scallop asked to
climb, the program climbing now means (each ring with its wall on the
tool's right). A build that writes format 4 does not read format 5.

Format 6 moved tabs from an operation's `passes` to the layout
(`[layout.tabs]`, [decision 0120](decisions/0120-tabs-on-the-layout.md)),
so that every operation leaves them. Read as format 6, a profile's tabs go
to every layout its setup holds, the first profile's where two ask, and
come off the operation, an inside profile's with `openings = true` so the
slug it cuts out of a window is still held; another operation's, which did
nothing, are dropped. Each is said in a note when the job is opened. The programs
change: a tab is now a bar from the lowest stock out to the waste's edge,
square to the outline, where it was a stretch of the cut lifted at the
cut's floor, and the clearings and finishes that cut before the profile
leave it too. A build that writes format 5 does not read format 6.

Format 7 took the number out of the tools: a tool's number is what a machine
has it loaded as ([decision 0132](decisions/0132-tool-numbers-are-the-machines.md)).
Read as format 7, a format-6 file's `number` on each tool is dropped, which is
said in a note, and its machines' `tool_numbers` are kept. Its programs cut as
they did; the tool numbers in them may be others. A build that writes format 6
does not read format 7.

Format 8 put a job's machines and its NC programs together: a machine holds its
programs ([decision 0136](decisions/0136-machines-and-their-programs.md)). Read
as format 8, each format-7 `[[output]]` and the `[machines.*]` it names are one
`[[machine]]`, what the machine is under `spec`, and each `[[output.setup]]` is one
of its programs, with the `folder` its output had, so every file is written where
it was. An NC program's own name is dropped, being in no file. A second one on a
machine already read is on a copy of it, `router (2)`, and a machine none was cut
on is left out. What was posted is kept, and reads as out of date once, as a
fingerprint no longer takes the machine's name. Every program is posted again byte
for byte. A build that writes format 7 does not read format 8.

Format 9 took away a machine's `description` and its `spindle`, which said what
the spindle takes a tool in. Both were notes that nothing cut or posted read.
Read as format 9, a format-8 machine's are dropped, as they are from a machine
library that has them. A build that writes format 8 does not read format 9.

A saved job says which camcraft wrote it, on the line after its format:

```toml
version = 9
written_by = "camcraft 0.29.0"
```

It is for the person reading the file. Nothing reads it for meaning, and no
file is refused over it. The app writes it each time it saves, and
`camcraft job --post` when it records what it wrote; a file only read keeps
the one it has, and a file written by hand leaves it out, as the
examples do.

A setting the format does not have is refused, never ignored: a misspelt key, or
one moved since the file was written, would otherwise leave the job cutting
without it. One of an operation's `passes`, `heights` or `linking` written
directly in the operation is named with the section it belongs in. Tool
libraries and machine profiles are read the same way.

A pick is saved as the model's name, the feature's number and a point on it. The
point is what the pick *is*: a model tessellated again or re-exported with its
faces in another order still has a face through that point. A model edited so the
point is on nothing any more says so, and nothing is cut until the pick is made
again ([decision 0002](decisions/0002-feature-references.md)).

### Every operation setting

The table below lists an operation's settings, each once for every strategy
that means the same by it: its place in the operation, which strategies have
it, what it takes, what leaving it out means, and the words the app shows it
by, with the tab it is on. Where a setting is named in every operation of a
file but only some read it, *Read by* lists those that do. One given to an
operation that does not read it changes none of its cuts, and CC266 warns of it. A
strategy still to be listed has its own settings described with it above. The table is written from the one description each
setting has in camcraft (`camcraft_job::entries`), which the job is
checked by and the app's panel and help are held to; a test holds this table
to it ([decision 0085](decisions/0085-an-operation-resolved.md)).

<!-- The table below is written from the settings' entries (crates/camcraft-job/src/entries/): write it anew with CAMCRAFT_RECORD_SETTINGS=1 cargo test -p camcraft-job --lib entries -->

| Setting | Read by | Value | Left out | Shown as |
|---|---|---|---|---|
| `name` | every strategy | a name | must be given |  |
| `strategy` | every strategy | `"parallel"`, `"scallop"`, `"3d-spiral"`, `"grain-finish"`, `"contour"`, `"ramp"`, `"pencil"`, `"project"`, `"morph"`, `"flat"`, `"spiral"`, `"radial"`, `"morphed-spiral"`, `"pocket-clearing"`, `"adaptive"`, `"profile"`, `"pocket"`, `"face"`, `"drill"`, `"bore"`, `"circular"`, `"thread"`, `"slot"`, `"trace"`, `"chamfer-2d"`, `"engrave"`, `"adaptive-2d"` | must be given |  |
| `tool` | every strategy | a name | none: it cannot run | (Tool) |
| `preset` | every strategy | a name | none | (Tool) |
| `enabled` | every strategy | `true` or `false` | `true` |  |
| `locates` | every strategy | a name | none: it bores no pin holes |  |
| `expressions` | every strategy | formulas, by setting | none |  |
| `selection` | every strategy | a table | given, each of its settings as left out | (Geometry) |
| `selection.faces` | every strategy | faces or edges picked | none | (Geometry) |
| `selection.edges` | every strategy | faces or edges picked | none | (Geometry) |
| `surfaces` | parallel, scallop, contour, ramp, pencil, project, morph, flat, spiral, radial, morphed-spiral | a table | given, each of its settings as left out | (Geometry) |
| `surfaces.model` | parallel, scallop, contour, ramp, pencil, project, morph, flat, spiral, radial, morphed-spiral | a table | given, each of its settings as left out | (Geometry) |
| `surfaces.model.action` | parallel, scallop, contour, ramp, pencil, project, morph, flat, spiral, radial, morphed-spiral | `"machine"`, `"avoid"` | `"machine"` | Model (Geometry) |
| `surfaces.group` | parallel, scallop, contour, ramp, pencil, project, morph, flat, spiral, radial, morphed-spiral | a list of tables | none | (Geometry) |
| `surfaces.group.action` | parallel, scallop, contour, ramp, pencil, project, morph, flat, spiral, radial, morphed-spiral | `"machine"`, `"avoid"` | must be given | Action (Geometry) |
| `surfaces.group.radial` | parallel, scallop, contour, ramp, pencil, project, morph, flat, spiral, radial, morphed-spiral | a length, mm; finite and at least zero | 0 | Extra on walls or Clearance beside (Geometry) |
| `surfaces.group.axial` | parallel, scallop, contour, ramp, pencil, project, morph, flat, spiral, radial, morphed-spiral | a length, mm; finite and at least zero | 0 | Extra on floors or Clearance above (Geometry) |
| `surfaces.group.faces` | parallel, scallop, contour, ramp, pencil, project, morph, flat, spiral, radial, morphed-spiral | faces or edges picked | none | (Geometry) |
| `boundary` | all but profile, pocket, face, drill, bore, circular, thread, slot, trace, chamfer-2d, engrave, adaptive-2d | a table | given, each of its settings as left out | (Geometry) |
| `boundary.kind` | all but profile, pocket, face, drill, bore, circular, thread, slot, trace, chamfer-2d, engrave, adaptive-2d | `"stock"`, `"bounding-box"`, `"silhouette"`, `"selection"` | `"stock"` | Boundary (Geometry) |
| `boundary.containment` | all but profile, pocket, face, drill, bore, circular, thread, slot, trace, chamfer-2d, engrave, adaptive-2d | `"center"`, `"inside"`, `"outside"` | `"center"` | Tool position (Geometry) |
| `boundary.margin` | all but profile, pocket, face, drill, bore, circular, thread, slot, trace, chamfer-2d, engrave, adaptive-2d | a length, mm; finite | 0 | Additional offset (Geometry) |
| `outline` | profile, pocket, adaptive-2d | `"silhouette"`, `"selection"` | `"silhouette"` | Contour or Pocket (Geometry) |
| `heights` | every strategy | a table | given, each of its settings as left out | (Heights) |
| `heights.clearance` | every strategy | a table | `"stock-top"` + 10 | Clearance (Heights) |
| `heights.clearance.ref` | every strategy | `"stock-top"`, `"stock-bottom"`, `"model-top"`, `"model-bottom"`, `"absolute"`, `"selection"` | `"stock-top"` | (Heights) |
| `heights.clearance.offset` | every strategy | a length, mm; finite | 0 | (Heights) |
| `heights.retract` | every strategy | a table | `"stock-top"` + 5 | Retract (Heights) |
| `heights.retract.ref` | every strategy | `"stock-top"`, `"stock-bottom"`, `"model-top"`, `"model-bottom"`, `"absolute"`, `"selection"` | `"stock-top"` | (Heights) |
| `heights.retract.offset` | every strategy | a length, mm; finite | 0 | (Heights) |
| `heights.top` | all but drill, trace, chamfer-2d, engrave | a table | the strategy's own | Top (Heights) |
| `heights.top.ref` | all but drill, trace, chamfer-2d, engrave | `"stock-top"`, `"stock-bottom"`, `"model-top"`, `"model-bottom"`, `"absolute"`, `"selection"` | `"stock-top"` | (Heights) |
| `heights.top.offset` | all but drill, trace, chamfer-2d, engrave | a length, mm; finite | 0 | (Heights) |
| `heights.bottom` | all but trace, chamfer-2d, engrave | a table | the strategy's own | Bottom (Heights) |
| `heights.bottom.ref` | all but trace, chamfer-2d, engrave | `"stock-top"`, `"stock-bottom"`, `"model-top"`, `"model-bottom"`, `"absolute"`, `"selection"` | `"stock-top"` | (Heights) |
| `heights.bottom.offset` | all but trace, chamfer-2d, engrave | a length, mm; finite | 0 | (Heights) |
| `passes` | every strategy | a table | given, each of its settings as left out | (Passes) |
| `passes.stepover` | all but 3d-spiral, grain-finish, contour, ramp, project, adaptive, profile, drill, slot, trace, chamfer-2d, engrave, adaptive-2d | a length, mm; finite and greater than zero | 1 | Stepover (Passes) |
| `passes.stepover` | adaptive, adaptive-2d | a length, mm; finite and greater than zero | 1 | Width of cut (Passes) |
| `passes.stepover` | 3d-spiral, grain-finish | a length, mm; finite and greater than zero | 1 | Maximum stepover (Passes) |
| `passes.stepdown` | contour, ramp, pocket-clearing, adaptive, profile, pocket, face, circular, slot, trace, engrave, adaptive-2d | a length, mm; finite and greater than zero | none: the whole depth in one level | Stepdown (Passes) |
| `passes.fine_stepdown` | adaptive | a length, mm; finite and greater than zero | none | Fine stepdown (Passes) |
| `passes.feed` | all but drill | a feed, mm/min; finite and greater than zero | 1200 | Cutting feed or Chip load (Tool) |
| `passes.stock_to_leave` | all but drill, thread, chamfer-2d, engrave | a table | given, each of its settings as left out | (Passes) |
| `passes.stock_to_leave.radial` | all but face, drill, thread, slot, chamfer-2d, engrave | a length, mm; finite | 0 | Walls (Passes) |
| `passes.stock_to_leave.axial` | all but drill, thread, chamfer-2d, engrave | a length, mm; finite | 0 | Floors (Passes) |
| `passes.max_cut_step` | all but adaptive, drill, bore, circular, thread, slot, trace, chamfer-2d, engrave, adaptive-2d | a length, mm; finite and greater than zero | 0.5 | Largest drop while cutting (Passes) |
| `passes.rpm` | every strategy | a speed, rev/min; greater than zero | the tool's | Spindle or Surface speed (Tool) |
| `passes.finishing` | contour, profile, pocket, bore | a table | none | Finishing passes (Passes) |
| `passes.finishing.passes` | contour, profile, pocket, bore | a count; at least one | one | Number of passes (Passes) |
| `passes.finishing.stepover` | contour, profile, pocket, bore | a length, mm; finite and greater than zero | a tenth of the tool | Stepover (Passes) |
| `passes.finishing.feed` | contour, profile, pocket, bore | a feed, mm/min; finite and greater than zero | the cutting feed | Finishing feed (Passes) |
| `passes.finishing.repeat` | contour, profile, pocket, bore | `true` or `false` | `false` | Repeat last pass (Passes) |
| `passes.smoothing` | all but drill, bore, circular, thread | `true` or `false` | `false` | Smoothing (Passes) |
| `passes.smoothing_tolerance` | all but drill, bore, circular, thread | a length, mm; finite and greater than zero | the job's tolerance | Smoothing tolerance (Passes) |
| `passes.feed_optimization` | all but 3d-spiral, grain-finish, adaptive, drill, bore, circular, thread, engrave, adaptive-2d | a table | none | Slow down in corners (Tool) |
| `passes.feed_optimization.max_directional_change` | all but 3d-spiral, grain-finish, adaptive, drill, bore, circular, thread, engrave, adaptive-2d | an angle, degrees; between 0 and 180 degrees | 25 | Slow at turns over (Tool) |
| `passes.feed_optimization.reduced_feed_radius` | all but 3d-spiral, grain-finish, adaptive, drill, bore, circular, thread, engrave, adaptive-2d | a length, mm; finite and at least zero | a twentieth of the tool | Slow on arcs under (Tool) |
| `passes.feed_optimization.reduced_feed_distance` | all but 3d-spiral, grain-finish, adaptive, drill, bore, circular, thread, engrave, adaptive-2d | a length, mm; finite and at least zero | a fifth of the tool | Slow-down distance (Tool) |
| `passes.feed_optimization.reduced_feed` | all but 3d-spiral, grain-finish, adaptive, drill, bore, circular, thread, engrave, adaptive-2d | a feed, mm/min; finite and greater than zero | half the cutting feed | Corner feed (Tool) |
| `passes.feed_optimization.only_inner_corners` | all but 3d-spiral, grain-finish, adaptive, drill, bore, circular, thread, engrave, adaptive-2d | `true` or `false` | `true` | Only inner corners (Tool) |
| `passes.use_grain` | all but pocket-clearing, adaptive, pocket, face, drill, thread, slot, engrave, adaptive-2d | `true` or `false` | `false` | Use grain direction (Passes) |
| `passes.against_grain_feed` | all but pocket-clearing, adaptive, pocket, face, drill, thread, slot, engrave, adaptive-2d | a percentage; a percentage above 0, up to 100 | 50 | Feed against the grain (Passes) |
| `passes.holder` | all but thread, slot, trace, engrave, adaptive-2d | a table | given, each of its settings as left out | (Tool) |
| `passes.holder.mode` | every strategy | `"off"`, `"pull-away"`, `"trim"`, `"fail"` | `"off"` | Shaft and holder (Tool) |
| `passes.holder.shank_clearance` | all but thread, slot, trace, engrave, adaptive-2d | a length, mm; finite and at least zero | 1 | Shaft clearance (Tool) |
| `passes.holder.holder_clearance` | all but thread, slot, trace, engrave, adaptive-2d | a length, mm; finite and at least zero | 5 | Holder clearance (Tool) |
| `linking` | every strategy | a table | given, each of its settings as left out | (Entry & travel) |
| `linking.retract_feed` | every strategy | a feed, mm/min; finite and greater than zero | 1500 | Retract feed (Tool) |
| `linking.plunge_feed` | every strategy | a feed, mm/min; finite and greater than zero | 300 | Plunge feed or Feed a revolution (Tool) |
| `linking.reorder` | parallel, spiral, radial, morphed-spiral | `true` or `false` | `true` | Reorder passes (Passes) |
| `linking.allow_reverse` | parallel, scallop, spiral, radial, morphed-spiral | `true` or `false` | `false` | Allow reversing (Passes) |
| `linking.safe_distance` | every strategy | a length, mm; finite and at least zero | 2 | Rapid clearance (Entry & travel) |
| `linking.stay_down` | all but ramp, project, drill, bore, circular, thread, chamfer-2d, engrave | a length, mm; finite and at least zero | the strategy's own | Stay-down distance (Entry & travel) |
| `linking.lead_radius` | parallel, scallop, 3d-spiral, grain-finish, contour, ramp, pencil, project, morph, spiral, radial, morphed-spiral, trace | a length, mm; finite and at least zero | a tenth of the tool | Vertical lead radius (Entry & travel) |
| `linking.ramp_angle` | contour, ramp, flat, pocket-clearing, adaptive, profile, pocket, face, slot, adaptive-2d | an angle, degrees; greater than 0 and less than 90 degrees | 2 | Ramp angle (Entry & travel) |
| `linking.ramp_feed` | contour, ramp, flat, pocket-clearing, adaptive, profile, pocket, face, slot, adaptive-2d | a feed, mm/min; finite and greater than zero | 60% of the cutting feed | Ramp feed (Tool) |
| `linking.leads` | profile, pocket, bore, circular, thread | a table | given, each of its settings as left out | Leads (Entry & travel) |
| `linking.leads.radius` | profile, pocket, bore, circular, thread | a length, mm; finite and greater than zero | a tenth of the tool | Arc radius (Entry & travel) |
| `linking.leads.sweep` | profile, pocket, bore, circular, thread | an angle, degrees; greater than 0 and at most 180 degrees | 90 | Arc sweep (Entry & travel) |
| `linking.leads.straight` | profile, pocket, bore, circular, thread | a length, mm; finite and at least zero | a tenth of the tool | Straight length (Entry & travel) |
| `linking.leads.vertical` | profile, bore, circular, thread | a length, mm; finite and at least zero | a tenth of the tool | Vertical radius (Entry & travel) |
| `linking.retraction` | every strategy | `"minimum"`, `"full"` | `"minimum"` | Lift to (Entry & travel) |
| `linking.entry` | flat, pocket-clearing, adaptive, profile, pocket, adaptive-2d | `"helix"`, `"plunge"`, `"ramp"` | the strategy's first | Entry (Entry & travel) |
| `linking.helix_diameter` | pocket-clearing, adaptive, profile, pocket, adaptive-2d | a length, mm; finite and greater than zero | the strategy's own for the tool | Helix diameter (Entry & travel) |
| `linking.ramp_stepdown` | contour, ramp, flat, pocket-clearing, adaptive, profile, pocket, face, adaptive-2d | a length, mm; finite and greater than zero | the stepdown, else the tool's diameter | Maximum depth per lap (Entry & travel) |
| `linking.ramp_stepdown` | slot | a length, mm; finite and greater than zero | the stepdown, else a tenth of the tool or 0.75 of its flutes if less | Maximum ramp depth (Entry & travel) |
| `angle` | face | an angle, degrees; finite | 0 | Pass angle (Passes) |
| `slope_from` | scallop, contour, ramp, project, morph, spiral, radial, morphed-spiral | an angle, degrees; at least 0 and less than 90 degrees | 0 | Slopes (Geometry) |
| `slope_to` | scallop, contour, ramp, project, morph, spiral, radial, morphed-spiral | an angle, degrees; greater than slope_from and at most 90 degrees | 90 | Slopes (Geometry) |
| `direction` | adaptive, adaptive-2d | `"both-ways"`, `"climb"`, `"conventional"` | `"climb"` | Direction (Passes) |
| `flat_areas` | pocket-clearing, adaptive | `true` or `false` | `true` | Levels at flats (Passes) |
| `machine_cavities` | adaptive | `true` or `false` | `true` | Enter closed pockets (Entry & travel) |
| `min_cutting_radius` | adaptive, adaptive-2d | a length, mm; finite and at least zero | 0: none: into every corner | Minimum corner radius (Passes) |
| `order` | adaptive, adaptive-2d | `"by-depth"`, `"by-area"` | `"by-depth"` | Order (Passes) |
| `rest_machining` | adaptive | `true` or `false` | `false` | (Geometry) |
| `ignore_stock_less_than` | adaptive | a length, mm; finite and at least zero | 0 | Ignore stock less than (Geometry) |
| `min_flat_stepdown` | adaptive | a length, mm; finite and at least zero | 0: none | Smallest step to a flat (Passes) |
| `min_axial_engagement` | adaptive | a length, mm; finite and at least zero | 0: none | Minimum depth of cut (Passes) |
| `shallow_areas` | adaptive | `true` or `false` | `false` | Extra levels on shallow slopes (Passes) |
| `min_shallow_stepdown` | adaptive | a length, mm; finite and greater than zero | 0.5 | Closest extra levels (Passes) |
| `max_shallow_stepover` | adaptive | a length, mm; finite and greater than zero | 2 | Widest terrace (Passes) |
| `slot_clearing` | adaptive, adaptive-2d | `true` or `false` | `false` | Slot clearing (Entry & travel) |
| `slot_width` | adaptive, adaptive-2d | a length, mm; any | 0: the tool's width |  |
| `stay_down_level` | adaptive | a percentage; a percentage from 0 to 100 | 100 | Stay-down detour (Entry & travel) |
| `stay_down_level` | adaptive-2d | a percentage; a percentage from 0 to 100 | 0 | Stay-down detour (Entry & travel) |
| `stay_down_clearance` | adaptive, adaptive-2d | a length, mm; finite and at least zero | 0 | Stay-down clearance (Entry & travel) |
| `lift_height` | adaptive, adaptive-2d | a length, mm; finite and at least zero | 0 | Stay-down lift (Entry & travel) |
| `feed_from_cut` | adaptive, adaptive-2d | `true` or `false` | `false` |  |
| `direction` | 3d-spiral, grain-finish | `"both-ways"`, `"climb"`, `"conventional"` | `"climb"` | Direction (Passes) |
| `order` | 3d-spiral | `"outside-in"`, `"inside-out"` | `"inside-out"` | Order (Passes) |
| `split` | grain-finish | an angle, degrees; between 0 and 90 degrees | 22.5 | Lines on slopes under (Passes) |
| `direction` | contour | `"both-ways"`, `"climb"`, `"conventional"` | `"climb"` | Direction (Passes) |
| `order` | contour | `"by-depth"`, `"by-area"` | `"by-depth"` | Order (Passes) |
| `direction` | face | `"both-ways"`, `"climb"`, `"conventional"` | `"both-ways"` | Direction (Passes) |
| `pass_extension` | face | a length, mm; finite and at least zero | the tool's radius | Pass extension (Passes) |
| `stock_offset` | face | a length, mm; finite | 0 | Stock offset (Geometry) |
| `padding_left` | face | a length, mm; finite | 0 | Left padding (Geometry) |
| `padding_right` | face | a length, mm; finite | 0 | Right padding (Geometry) |
| `padding_front` | face | a length, mm; finite | 0 | Front padding (Geometry) |
| `padding_back` | face | a length, mm; finite | 0 | Back padding (Geometry) |
| `angle` | parallel | an angle, degrees; any | 0 | Pass angle (Passes) |
| `direction` | scallop | `"both-ways"`, `"climb"`, `"conventional"` | `"climb"` | Direction (Passes) |
| `order` | scallop, flat | `"outside-in"`, `"inside-out"` | `"outside-in"` | Order (Passes) |
| `direction` | ramp, flat | `"both-ways"`, `"climb"`, `"conventional"` | `"climb"` | Direction (Passes) |
| `flat_areas` | ramp | `true` or `false` | `true` | Levels at flats (Passes) |
| `direction` | pencil | `"both-ways"`, `"climb"`, `"conventional"` | `"both-ways"` | Direction (Passes) |
| `bitangency_angle` | pencil | an angle, degrees; greater than 0 and less than 180 degrees | 20 | Bitangency angle (Passes) |
| `overthickness` | pencil | a length, mm; finite and at least zero | 0 | Overthickness (Passes) |
| `stepovers` | pencil | a count; any | 0 | Passes each side (Passes) |
| `direction` | project | `"both-ways"`, `"one-way"`, `"other-way"` | `"both-ways"` | Direction (Passes) |
| `axial_offset` | project | a length, mm; finite | 0 | Axial offset (Passes) |
| `direction` | morph | `"both-ways"`, `"one-way"`, `"other-way"` | `"both-ways"` | Direction (Passes) |
| `centre` | spiral, radial | a length, mm; finite | the boundary's middle | Center (Passes) |
| `centre` | morphed-spiral | a length, mm; finite | the point furthest inside | Center (Passes) |
| `inner_radius` | spiral, radial | a length, mm; finite and at least zero | 0 | Inner radius (Passes) |
| `outer_radius` | spiral, radial | a length, mm; zero, or finite and greater than inner_radius | 0: all of the boundary | Outer radius (Passes) |
| `direction` | spiral, morphed-spiral | `"both-ways"`, `"climb"`, `"conventional"` | `"climb"` | Direction (Passes) |
| `order` | spiral, morphed-spiral | `"outside-in"`, `"inside-out"` | `"outside-in"` | Order (Passes) |
| `angle_from` | radial | an angle, degrees; finite | 0 | Angles (Passes) |
| `angle_to` | radial | an angle, degrees; greater than angle_from and at most a turn past it | 360 | Angles (Passes) |
| `direction` | radial | `"both-ways"`, `"outward"`, `"inward"` | `"both-ways"` | Direction (Passes) |
| `min_ring_length` | pocket-clearing | a length, mm; finite and at least zero | 3 | Shortest ring (Passes) |
| `conventional` | pocket-clearing, profile, pocket | `true` or `false` | `false` | Direction (Passes) |
| `side` | profile | `"outside"`, `"inside"`, `"on"` | `"outside"` | Cut (Geometry) |
| `peck` | drill | a length, mm; finite and greater than zero | in one go; pecking by depth, one diameter of the tool | Peck or Peck (Passes) |
| `dwell` | drill | a time, seconds; finite and at least zero | none | Dwell (Passes) |
| `peck_by_depth` | drill | `true` or `false` | `false` | Pecks by depth (Passes) |
| `break_through` | drill | a length, mm; finite and at least zero | to the far face | Break through (Passes) |
| `spot` | drill | a length, mm; finite and greater than zero | drilled, not spotted | Spot (Passes) |
| `use_ramp_angle` | bore | `true` or `false` | `true` | Use ramp angle (Passes) |
| `ramp_angle` | bore | an angle, degrees; greater than 0 and less than 90 degrees | 2 | Angle (Passes) |
| `pitch` | bore | a length, mm; finite and greater than zero | 1 | Pitch (Passes) |
| `multiple_passes` | bore, circular | `true` or `false` | `false` | Multiple passes (Passes) |
| `stepovers` | bore, circular | a count; from 1 to 1000 | 2 | Number of passes (Passes) |
| `conventional` | bore, circular | `true` or `false` | `false` | Direction (Passes) |
| `repeat` | bore, circular | `true` or `false` | `false` | Repeat last pass (Passes) |
| `lead_to_center` | bore, circular | `true` or `false` | `false` | Lead to center (Entry & travel) |
| `even_stepdowns` | circular, adaptive-2d | `true` or `false` | `false` | Even stepdowns (Passes) |
| `pitch` | thread | a length, mm; finite and greater than zero | 1 | Pitch (Passes) |
| `pitch_diameter_offset` | thread | a length, mm; finite | 0 | Pitch diameter offset (Passes) |
| `hand` | thread | `"right"`, `"left"` | `"right"` | Threading hand (Passes) |
| `conventional` | thread | `true` or `false` | `false` | Direction (Passes) |
| `multiple_passes` | thread | `true` or `false` | `false` | Multiple passes (Passes) |
| `stepovers` | thread | a count; from 1 to 1000 | 2 | Number of passes (Passes) |
| `helical_leads` | thread | `true` or `false` | `true` | Helical leads (Entry & travel) |
| `lead_to_center` | thread | `true` or `false` | `true` | Lead to center (Entry & travel) |
| `backoff_distance` | slot | a length, mm; finite and at least zero | 0 | Backoff distance (Passes) |
| `ramp_clearance_height` | slot | a length, mm; finite and at least zero | 2.5 | Ramp starts above Top (Entry & travel) |
| `repeat` | slot | `true` or `false` | `false` | Repeat last pass (Passes) |
| `preserve_order` | slot, trace, chamfer-2d | `true` or `false` | `false` | Preserve order (Passes) |
| `compensation` | trace | `"center"`, `"left"`, `"right"` | `"center"` | Sideways compensation (Geometry) |
| `axial_offset` | trace | a length, mm; finite | 0 | Axial offset (Passes) |
| `pass_extension` | trace | a length, mm; finite and at least zero | 0 | Pass extension (Passes) |
| `max_angle` | trace | an angle, degrees; greater than 0 and at most 90 degrees | 90 | Maximum angle (Passes) |
| `stepdowns` | trace | a count; from 1 to 1000 | 1 | Number of stepdowns (Passes) |
| `order` | trace | `"by-depth"`, `"by-area"` | `"by-depth"` | Order (Passes) |
| `both_ways` | trace | `true` or `false` | `false` | Both ways (Passes) |
| `repeat` | trace | `true` or `false` | `false` | Repeat last pass (Passes) |
| `keep_tool_down` | trace | `true` or `false` | `false` | Keep tool down (Entry & travel) |
| `lead_in` | trace | `true` or `false` | `false` | Lead-in (Entry & travel) |
| `lead_out` | trace | `true` or `false` | `false` | Lead-out (Entry & travel) |
| `width` | chamfer-2d | a length, mm; finite and at least zero | 0 | Chamfer width (Passes) |
| `tip_offset` | chamfer-2d | a length, mm; finite and at least zero | 1 | Chamfer tip offset (Passes) |
| `clearance` | chamfer-2d | a length, mm; finite and at least zero | 0 | Chamfer clearance (Passes) |
| `finishing_overlap` | chamfer-2d | a length, mm; finite and at least zero | 0 | Finishing overlap (Passes) |
| `depth` | engrave | a length, mm; finite and greater than zero | 0.95 of how deep its flank reaches | Depth (Passes) |
| `sharp_corner_angle` | engrave | an angle, degrees; from 0 to 180 degrees | 165 | Sharp corner angle (Passes) |

A new operation, in wood, starts with these formulas, each kept with it ([Expressions](#expressions)):

| Strategy | Setting | Formula |
|---|---|---|
| parallel | `passes.stepover` | `tool_cornerRadius > tolerance ? Math.roundto(Math.sqrt(2 * (tool_cornerRadius^2 - (tool_cornerRadius - tolerance)^2)); 0.001) : Math.roundto(tool_diameter / 4; 0.001)` |
| parallel | `linking.plunge_feed` | `tool_feedCutting / 3` |
| scallop | `passes.stepover` | `tool_cornerRadius > tolerance ? Math.roundto(Math.sqrt(2 * (tool_cornerRadius^2 - (tool_cornerRadius - tolerance)^2)); 0.001) : Math.roundto(tool_diameter / 4; 0.001)` |
| scallop | `linking.plunge_feed` | `tool_feedCutting / 3` |
| 3d-spiral | `passes.stepover` | `tool_cornerRadius > tolerance ? Math.roundto(Math.sqrt(2 * (tool_cornerRadius^2 - (tool_cornerRadius - tolerance)^2)); 0.001) : Math.roundto(tool_diameter / 4; 0.001)` |
| 3d-spiral | `linking.plunge_feed` | `tool_feedCutting / 3` |
| grain-finish | `passes.stepover` | `tool_cornerRadius > tolerance ? Math.roundto(Math.sqrt(2 * (tool_cornerRadius^2 - (tool_cornerRadius - tolerance)^2)); 0.001) : Math.roundto(tool_diameter / 4; 0.001)` |
| grain-finish | `linking.plunge_feed` | `tool_feedCutting / 3` |
| contour | `linking.plunge_feed` | `tool_feedCutting / 3` |
| contour | `linking.ramp_feed` | `tool_feedPlunge` |
| ramp | `linking.plunge_feed` | `tool_feedCutting / 3` |
| ramp | `linking.ramp_feed` | `tool_feedPlunge` |
| pencil | `passes.stepover` | `tool_diameter * 0.5` |
| pencil | `linking.plunge_feed` | `tool_feedCutting / 3` |
| project | `linking.plunge_feed` | `tool_feedCutting / 3` |
| morph | `passes.stepover` | `tool_cornerRadius > tolerance ? Math.roundto(Math.sqrt(2 * (tool_cornerRadius^2 - (tool_cornerRadius - tolerance)^2)); 0.001) : Math.roundto(tool_diameter / 4; 0.001)` |
| morph | `linking.plunge_feed` | `tool_feedCutting / 3` |
| flat | `passes.stepover` | `tool_diameter * 0.3` |
| flat | `linking.plunge_feed` | `tool_feedCutting / 3` |
| flat | `linking.ramp_feed` | `tool_feedPlunge` |
| spiral | `passes.stepover` | `tool_cornerRadius > tolerance ? Math.roundto(Math.sqrt(2 * (tool_cornerRadius^2 - (tool_cornerRadius - tolerance)^2)); 0.001) : Math.roundto(tool_diameter / 4; 0.001)` |
| spiral | `linking.plunge_feed` | `tool_feedCutting / 3` |
| radial | `passes.stepover` | `tool_cornerRadius > tolerance ? Math.roundto(Math.sqrt(2 * (tool_cornerRadius^2 - (tool_cornerRadius - tolerance)^2)); 0.001) : Math.roundto(tool_diameter / 4; 0.001)` |
| radial | `linking.plunge_feed` | `tool_feedCutting / 3` |
| morphed-spiral | `passes.stepover` | `tool_cornerRadius > tolerance ? Math.roundto(Math.sqrt(2 * (tool_cornerRadius^2 - (tool_cornerRadius - tolerance)^2)); 0.001) : Math.roundto(tool_diameter / 4; 0.001)` |
| morphed-spiral | `linking.plunge_feed` | `tool_feedCutting / 3` |
| pocket-clearing | `passes.stepover` | `tool_diameter * 0.6` |
| pocket-clearing | `passes.stepdown` | `Math.min(tool_fluteLength * 0.75; tool_diameter * 0.1)` |
| pocket-clearing | `linking.plunge_feed` | `tool_feedCutting / 3` |
| pocket-clearing | `linking.ramp_feed` | `tool_feedPlunge` |
| adaptive | `passes.stepover` | `Math.min(tool_diameter * tool_diameter * 0.25 / maximumStepdown; tool_diameter * 0.4)` |
| adaptive | `passes.stepdown` | `Math.min(tool_fluteLength * 0.75; tool_diameter * 2.5)` |
| adaptive | `min_cutting_radius` | `tool_diameter * 0.1` |
| adaptive | `stay_down_clearance` | `Math.max(Math.min(tool_diameter * 0.1; 15mm); 2mm)` |
| adaptive | `linking.plunge_feed` | `tool_feedCutting / 3` |
| adaptive | `linking.ramp_feed` | `tool_feedPlunge` |
| adaptive | `passes.fine_stepdown` | `Math.min(tool_diameter * 0.25; maximumStepdown / 2)` |
| profile | `passes.stepdown` | `tool_fluteLength * 0.75` |
| profile | `linking.plunge_feed` | `tool_feedCutting / 3` |
| profile | `linking.ramp_feed` | `tool_feedPlunge` |
| pocket | `passes.stepover` | `tool_diameter * 0.6` |
| pocket | `passes.stepdown` | `Math.min(tool_fluteLength * 0.75; tool_diameter * 0.1)` |
| pocket | `linking.plunge_feed` | `tool_feedCutting / 3` |
| pocket | `linking.ramp_feed` | `tool_feedPlunge` |
| face | `passes.stepover` | `Math.max((tool_diameter - 2 * tool_cornerRadius) * 0.7; tool_diameter * 0.05)` |
| face | `pass_extension` | `tool_diameter / 2 + tolerance` |
| face | `linking.plunge_feed` | `tool_feedCutting / 3` |
| face | `linking.ramp_feed` | `tool_feedPlunge` |
| bore | `passes.stepover` | `tool_diameter * 0.5` |
| bore | `linking.leads.straight` | `tool_diameter * 0.05` |
| bore | `linking.plunge_feed` | `tool_feedCutting / 3` |
| circular | `passes.stepover` | `tool_diameter * 0.5` |
| circular | `linking.leads.straight` | `tool_diameter * 0.05` |
| circular | `linking.plunge_feed` | `tool_feedCutting / 3` |
| thread | `pitch` | `tool_type == 'thread mill' ? tool_threadPitch : 1mm` |
| thread | `linking.leads.straight` | `tool_diameter * 0.05` |
| thread | `linking.plunge_feed` | `tool_feedCutting / 3` |
| slot | `linking.plunge_feed` | `tool_feedCutting / 3` |
| slot | `linking.ramp_feed` | `tool_feedPlunge` |
| trace | `linking.plunge_feed` | `tool_feedCutting / 3` |
| chamfer-2d | `clearance` | `tool_diameter * 0.1` |
| chamfer-2d | `linking.plunge_feed` | `tool_feedCutting / 3` |
| engrave | `linking.plunge_feed` | `tool_feedCutting / 3` |
| adaptive-2d | `passes.stepover` | `tool_diameter * 0.4` |
| adaptive-2d | `passes.stepdown` | `Math.min(tool_fluteLength * 0.75; tool_diameter * 2.5)` |
| adaptive-2d | `min_cutting_radius` | `tool_diameter * 0.1` |
| adaptive-2d | `stay_down_clearance` | `Math.max(Math.min(tool_diameter * 0.1; 15mm); 2mm)` |
| adaptive-2d | `linking.plunge_feed` | `tool_feedCutting / 3` |
| adaptive-2d | `linking.ramp_feed` | `tool_feedPlunge` |

<!-- The table above is written from the settings' entries. -->

## Shank, holder and machine

The whole tool is checked, not only what cuts
([decision 0021](decisions/0021-shank-and-holder.md)). From the tip up it is the
cutter, a neck at the cutting diameter (a thread mill's at its tooth's root) to
`shoulder_length`, the shank
(`shank_diameter`) to `stickout`, how far it comes out of what holds it, and
then that: the tool's own `holder`, segments from its face up, each a cylinder
or a taper:

```toml
[tools.rough.holder]
name = "ER20 nut"
segments = [
  { length = 19.5, diameter = 35.0 },
  { length = 10.0, lower_diameter = 35.0, upper_diameter = 42.0 },
]
```

A tool without a holder is held by the spindle nose of the machine its setup is
generated for ([Machines and programs](#machines-and-programs)). The job
keeps its machines as it keeps its tools, a copy, which may carry the `id` of
the library machine it follows:

```toml
[[machine]]
name = "Shop router"

[machine.spec]
post = "grbl"
nose = [
  { length = 19.5, diameter = 35.0 },
  { length = 6.5, diameter = 35.0 },
  { length = 15.0, diameter = 78.0 },
  { length = 160.0, diameter = 80.0 },
]

[[machine.program]]
setup = "top"
```

A machine's `tool_table` says which cutter it holds under each number, and its
`tool_numbers` and `given_numbers` number the job's tools; they change what is
posted, not what is cut
([Tool numbers on each machine](#tool-numbers-on-each-machine)).

A machine's `post` (`masso` where left out) is the post every program on it
is written with, its controller's ([Posts](#posts),
[decision 0081](decisions/0081-the-post-is-the-machines.md)). A machine that
says nothing else is no machine to a
run: nothing holds a tool but its own holder, and nothing says how it moves.

`holders = true` marks a machine whose tools sit in holders of their own (ISO30,
BT30, ISO20): its nose is then the spindle's nose and body from the holder's
gauge line up, and stands on top of each tool's holder; a tool with no holder
of its own is held by it as on any other machine. A tool changer that gives
no nose has only each tool's holder checked, nothing above it. The app
has figures a machine can start from: an 80 mm ER20 spindle (its nose from the
GDK80's drawing), a 4 HP ISO30 ATC spindle (its body from the 3D model its seller
publishes of the AV40S, the parts of the body that are not round drawn as wide as
they reach), and three mills' spindles
([What its spindle does](#what-its-spindle-does)). They are copied into a machine
of your own, never machines themselves, since a spindle says nothing of the
controller of the machine it is on. The built-in holders are the ER11 to ER32
nuts, the BT30 ER25 and ER32 holders, and ISO30 ER16 to ER32 holders, their 50 mm
flange drawn from a maker's drawing. What a tool
leaves out (flute length, stickout, shank diameter) is assumed and said
(CC216).

A person's machines are kept in a machine library beside the tool
library (`machines.toml` in the same app-data folder or the app's shared
folder, or wherever `CAMCRAFT_MACHINE_LIBRARY` points), a table `[machines.<name>]`
for each, holding what a job's `[machine.spec]` holds. The app puts the machine
chosen into the job, as it puts tools: a job has each machine once, by its `id`,
and another of the same name goes in as `router (2)`. The job's copy follows the
library's from then on, its name too, in the app
([decision 0077](decisions/0077-jobs-follow-their-libraries.md)); the command
line reads the job file as it is, whatever the library holds.

**Checking** sweeps everything above the flutes through the stock, part and
stock as they stand, alongside every move, cutting nothing: where it would meet
the stock is CC108, a failure, with the deepest it went and how far out of the
holder the tool would have to be to clear. Contact is actual, not by a
clearance, and the body is taken twice the operation's tolerance (the job's,
and smoothing's where it smooths) narrower: the wall one pass left and the tool
on another are each only known to that.

**Avoiding** is each operation's, `passes.holder`:

```toml
passes = { holder = { mode = "trim", shank_clearance = 1.0, holder_clearance = 5.0 } }
```

`mode` is `off` (the default: the check says where),
`pull-away`, `trim` or `fail`; the clearances are how near the shank and the
holder may come (1 and 5 mm), nothing or more. A finish over the part (parallel,
scallop, 3D spiral, grain finish, spiral, radial, morphed spiral, pencil,
project, morph) and a 2D chamfer drop the rest of the tool onto the
part and the stock as one tool, and lift the pass clear or cut it out
there. Contour, ramp and flat, at fixed heights, trim. Adaptive and pocket clearing
shrink what each level may clear by where the rest of the tool would meet the
part above it, and trim where the levels above left stock it would meet.
Drilling skips a hole it cannot reach. `fail` stops the operation at the
first place it would meet anything. A face, a profile, a 2D pocket, a bore and
a circular take only `fail`; a thread, a slot, a trace, an engraving and 2D
adaptive take none of them. Their cuts are then as with `off`, and
CC266 says so. Whatever the strategy, with any mode but `off` the links lift
over the stock by the rest of the tool too, and stay down between passes only
where it keeps clear.

### How a machine moves

A machine may say how it moves
([decision 0053](decisions/0053-how-a-machine-moves.md)): each axis's top
speed, X, Y and Z, in mm/min; how quickly each speeds up and slows down, in
mm/s²; and its junction deviation, in millimetres, how far it may stray from
a corner going round it without stopping, which decides how fast it takes
one. All three or none:

```toml
[machine.spec.motion]
top_speed = [15240.0, 15240.0, 7620.0]
acceleration = [700.0, 700.0, 700.0]
junction_deviation = 0.006
```

These are what the machine *does*, best fitted from a timed run of it, and
may differ from what its controller is set to: the router these figures were
fitted to has every axis set to 500 mm/s², and its runs fit 700, since its
controller takes corners more briskly than the model here does. Its top
speeds are its controller's (600 in/min across, 300 down). They are an
example to start from, not a default: a machine that does not say how it
moves is reported as before, and nothing is assumed of it. Every figure is in
millimetres, whatever a program is posted in.

**Where the figures come from.** A controller's own settings are a start:
GRBL's and grblHAL's `$110` to `$112` (mm/min) are the top speeds,
`$120` to `$122` (mm/s²) the accelerations and `$11` (mm) the junction
deviation, read with `$$`; LinuxCNC's are each axis's `MAX_VELOCITY` (mm/s,
times 60) and `MAX_ACCELERATION`; other controllers list a maximum speed and
acceleration for each axis, in inches on some (25.4 mm to the inch). A
controller that asks for a corner or path tolerance in place of a junction
deviation means much the same; one that asks for neither can start at
0.01 mm, GRBL's own. Better than any setting is a fit from a timed run: time
a program on the machine and change the figures until camcraft's time
agrees, as the router above was fitted. The app starts a machine's motion
from a kind of machine, named for how it is built and driven, with
examples: a light router driven by belts (such as the X-Carve), a router
driven by lead screws (the LongMill), a fast gantry router with ball screws
(the Onefinity Elite, these figures) and a heavy cast-iron router with ball
screws (the Tormach 24R), each with the figures of the machine it names
first, to be replaced with the machine's own
([decision 0053](decisions/0053-how-a-machine-moves.md) says where each comes
from).

A machine may also say the fastest feed a program may ask of it outside
rapids, `fastest_feed`, in mm/min, beside its motion:

```toml
[machine.spec]
fastest_feed = 7620.0
```

Left out, it is the slower of the machine's X and Y top speeds. It is what
adaptive clearing fed from the cut goes at through air, and its thin cuts no
faster (`feed_from_cut`, [decision 0070](decisions/0070-feed-from-the-cut.md));
each axis's share of such a move is held to that axis's top speed too, so a
move down goes no faster than Z does. A machine that is not rigid enough to
move at its top speed and stop without a jolt lowers it. Adaptive clearing
reads it only where the machine says how it moves. A preset worked out for
a metal holds its feed to it too; the app edits it on the machine's
*Motion* tab, under its motion.

Given it, the run times every operation as the machine makes it, the way a
motion controller's planner does: each move speeds up and slows down at the
axes' accelerations, shared out along it as the axis that reaches its own
first allows; no feed goes faster than the axes do along it, and a rapid goes
at that; a corner is taken as fast as the junction deviation allows
(GRBL's rule), straight on without slowing and straight back from a stop; an
arc no faster than its plane's acceleration holds the tool on it, v²/r. Each
operation is timed from where its path starts, at rest, to its end, at rest.
**What the time leaves out:** the tool change before each operation, and its
first approach, from wherever the change leaves the machine across and down
to where the path starts, are not timed, since where the machine is then is
the controller's, not the job's. A controller's clock for the same program
reads a second or two longer for each operation, and longer by however long
its tool change takes. The planner is
`camcraft_toolpath::path::motion`, and nothing it finds changes the program.

The run then says, for each operation and for the setup, the time on the
machine beside the time at the feeds asked, every feed from end to end at
its feed and every rapid at the machine's top speed along it:

```text
parallel: 174 passes, 171 links stayed down, ..., 6.5 min at the feeds asked, 6.7 min on machine 'router' from where its path starts
on machine 'router': 20.1 min in all, 19.5 min at the feeds asked, each operation from where its path starts: not the tool changes, nor each tool's first approach from wherever the change leaves the machine, so a controller's clock reads a little longer
```

(`fixtures/jobs/ops-3d.camcraft` on the router above, its four operations.)

and the checks note an operation whose cuts go on average at under 80% of
the feed they ask for, saying what share of their length is cut at under
half of it (CC236), and one with feeds faster than the machine's axes go
along them, which are timed at the top speed and posted as written (CC237).
The app's machining times are the machine's then too, with the time at the
feeds asked in their hover. The app edits a machine's motion on its *Motion*
tab in the machine library, which the job's copy follows
([app.md](app.md#machine-library)).

### What its spindle does

A machine may say what its spindle can do, each figure on its own, from its
nameplate or its maker's sheet:

```toml
[machine.spec]
min_rpm = 0
max_rpm = 8000
power = 2.5
rated_rpm = 5030
reverses = false
coolant = ["flood"]
```

- `min_rpm` and `max_rpm`, in rev/min: the slowest and the fastest the
  spindle turns.
- `power`, in kW, and `rated_rpm`, in rev/min, the speed from which the
  spindle has all of it: its nameplate's rated speed. Below it the spindle's
  torque stays what it is there and its power falls with the speed; above it
  its power stays and its torque falls, `P · 30 000 / (π n)` N·m. Left out,
  `rated_rpm` is `max_rpm`, as a router's spindle is rated at its top speed:
  a 2.2 kW spindle rated at 24 000 rev/min has about 0.88 N·m at any speed
  below it. The figures above, 2.5 kW from 5 030 rev/min, give the 4.7 N·m
  at 500 rev/min and 3.0 N·m at 8 000 its maker publishes. A `power` with
  neither `rated_rpm` nor `max_rpm` has no speed to rate it at: it is kept,
  but nothing is held to the spindle's torque, and the run's power line and a
  preset worked out on the machine say so.
- `reverses`: whether it turns counter-clockwise too.
- `coolant`: the coolant the machine has, of the kinds a tool asks for
  (`flood`, `mist`); `[]` says it has none.
- `rough_conventional = true`: a machine whose screws have play, which
  climbing pulls into the cutter by the play, so it should rough
  conventional. In a metal stock, a new operation the app makes on such a
  machine cuts conventional where it clears (adaptive and 2D adaptive, pocket
  clearing, a 2D pocket, facing); nothing else reads it, and a run never
  does.

Each is optional, and one left out is not checked: a machine written before
these keys reads and is checked as before. Given, the checks hold every
operation of a setup cut on the machine to them, whether or not the machine
says how it moves: a spindle speed, the operation's or its tool's, outside
`min_rpm` to `max_rpm` fails (CC118); a tool turning counter-clockwise on a
spindle with `reverses = false` fails (CC119); a tool asking for coolant the
machine does not have is noted (CC250). A speed the machine has, and a tool
turning clockwise on a spindle that cannot reverse, pass CC118 and CC119.
Where the machine says its power and a speed to rate it at, a cut in a metal
that asks more torque than the spindle has at its speed is noted (CC251,
[What cutting a metal asks](#what-cutting-a-metal-asks)). A spindle slower at its fastest than at its slowest, a
power not above zero, or a rated speed of nought or above `max_rpm` is
refused, as a nose segment of no length is.

The app has three to start from. One is the Langmuir MR-1, a small gantry mill
for steel, with the figures above from its maker's brochure, and its top feed
across, 2 540 mm/min, as its `fastest_feed`: no acceleration is published for it,
so it says nothing of how it moves (its Z's top feed, 1 016 mm/min, has nowhere
to go without one). The other two are kinds of machine: a *benchtop mill*, 80 to
5 000 rev/min, its screws with play (`rough_conventional`), and a *machining
centre*, to 10 000 rev/min. Each is to be given the machine's own figures. The
app edits all of these on a machine's *Spindle* tab
([app.md](app.md#machine-library)).

### The chip each tooth takes

Asked (`camcraft job --chips`), as a run cuts each operation into the
simulated stock, it reads, before
each move cuts, which elements of the tool are cutting and moving into
it: its underside, at each cell of its footprint, and its side, round its
rim. The side reads the stock just outside the rim, and counts a cell
ahead of the tool only where the path, followed on from there, brings the
tool over it to cut it, as the simulator would: a wall the tool runs beside,
or stops short of, it never cuts, and how deep a cut is comes only from
what it does cut. Each such element takes a chip `fz · (f · n)`, `f` the direction the tool
travels in, `n` the element's outward normal, and `fz` the chip load at the
speed the machine reaches there, `v / (rpm × flutes)`: at the speeds its
motion gives, where the job says how the machine moves, and at the feeds
asked where it does not. On a flat cutter's side this is the textbook
`fz · sin φ` of an edge at angle φ into its cut, and the thickest is chip
thinning's `fz · sin(acos(1 − 2·ae/D))` at a radial width `ae`; on a ball,
a ramp or a plunge it is the same rule through the tool's underside
([decision 0054](decisions/0054-the-chip-a-tooth-takes.md)). Reading it
changes nothing the run makes, but takes time, a fifth to a half more on a
run of mostly 3D finishing, so the command line reads it only when asked;
not asked, a run says nothing of chips. The app reads it on every run, and
shows it under the playhead and in the path's colours
([decision 0056](decisions/0056-what-the-tool-did-in-the-app.md),
[app.md](app.md#simulate-and-the-dock)).

Each chip is set against the window a bit of its diameter wants in what the
stock is made of ([above](#a-job-file), [decision 0061](decisions/0061-what-the-stock-is-made-of.md)),
from one bit maker's charts for its solid carbide two-flute spirals, in
millimetres a tooth:

| Kind | 1/8 in | 1/4 in | 3/8 in | 1/2 in |
|---|---|---|---|---|
| softwood | 0.15–0.20 | 0.18–0.23 | 0.20–0.25 | 0.23–0.28 |
| hardwood | 0.08–0.13 | 0.13–0.18 | 0.15–0.20 | 0.18–0.23 |
| plywood | 0.08–0.13 | 0.13–0.18 | 0.15–0.20 | 0.18–0.23 |
| MDF | 0.13–0.18 | 0.15–0.20 | 0.18–0.23 | 0.20–0.25 |
| hard plastic | 0.05–0.10 | 0.10–0.15 | 0.10–0.15 | 0.15–0.20 |

straight between, and the most cut by a quarter at two diameters deep and by
half at three. A stock that does not say what it is made of is held to
hardwood's, and the line says it was assumed; soft plastic has no chart, and
its line says its chips are not measured. Nothing else is entered: the tool's
diameter and flutes and the spindle speed are the job's. A tool that does not
say how many flutes it has is given no chips, and the run says so.

In a metal ([decision 0083](decisions/0083-metals.md)) the window is the
metal's own, for its grade and for what the tool is made of (`material`,
carbide where the tool does not say, and the line says it was assumed): from
the thinnest chip any published source gives a tool of that diameter, never
under 0.007 mm, the chip an edge is found to cut at, to the thickest any
gives. For carbide, in millimetres a tooth:

| Metal | 1/8 in | 1/4 in | 3/8 in | 1/2 in |
|---|---|---|---|---|
| mild steel | 0.007–0.025 | 0.017–0.051 | 0.035–0.064 | 0.052–0.076 |
| alloy steel, annealed or pre-hardened | 0.007–0.013 | 0.017–0.025 | 0.025–0.035 | 0.025–0.052 |
| tool steel, annealed | 0.007–0.013 | 0.012–0.025 | 0.025–0.026 | 0.025–0.035 |
| aluminium | 0.025–0.038 | 0.051–0.079 | 0.076–0.127 | 0.102–0.165 |
| brass | 0.022–0.025 | 0.051–0.055 | 0.064–0.096 | 0.071–0.136 |

and for HSS the decision gives them. A metal's most holds to one and a half
diameters deep (one in aluminium) and is half at three; a full-width cut is
noted past one diameter deep in steel and brass and half of one in
aluminium. A metal has no grain, so CC240 is never raised for one.

After each operation's line the run says what share of its cutting time,
and of its length, cuts a chip below, inside and above the window, and its
largest chip and where (and, for an operation so long that its moves pass the
4 294 967 295 samples a reading holds, how many moves past that were not read):

```text
rough: chips at the feeds asked: cutting 3.3 min, of that time 100% below, 0% inside and 0% above the 0.124 to 0.174 mm window for a 6.00 mm bit in hardwood, taken as the stock does not say what it is made of, of that length 100%, 0% and 0%; largest 0.042 mm at X-8.578 Y2.946 Z7.000
```

(`fixtures/jobs/slotted.camcraft`, its tool given two flutes, at the feed
asked: 1500 mm/min at 18 000 rev/min is 0.042 mm a tooth), and the checks
note an operation that clears stock (adaptive clearing, 3D and 2D,
pocket clearing, a 2D pocket, facing) and spends more than a quarter of its
cutting time with a chip under the window, where an edge is likely to rub
rather than cut, naming the move longest so (CC238), and full-width cuts
deeper than half the bit's diameter, where chips have no way out but up
(CC239), the depth how deep what the cut takes stands everywhere across
its width, not the walls of a channel it runs along, even where a later
pass takes them, as the passes widening a slot take the walls its laps run
between, nor a corner the next move drives into: the depth for a downcut bit, the stricter, as a job does not say
which way its bit lifts chips, an upcut bit being held to one diameter in
practice. A finish takes a thin chip by design, so it is not noted under
the window, which is a chart for cutting into the stock; its line of chips
still says where its time goes. These are risk flags, not predictions: a
chip under the window does not mean a burn, nor one over it a broken bit.

Where the stock says which way its grain runs, and the setup looks down on
its top or up at its bottom, the reading also finds the walls each operation
cuts against the grain (CC240). The edge at a wall moves along it at the
spindle's speed, the same way whichever way the tool travels: with a
clockwise spindle, a wall whose line is turned clockwise from the grain, seen
from above, is cut against it. Cut conventional, the edge leaves the wall
lifting its fibres, where tear-out is found; cut climbing, it comes to the
wall pressing them in. So the note is for a stretch, at least as long as the
bit is wide, that cuts a wall conventional turned 20° to 80° against the
grain, and still there when the operation is done (a clearing pass's side,
which its next pass takes away, is not counted): its share of the
operation's cutting length, and where the longest such stretch runs;
the app marks it on the path and lists it in the analysis with the other
notes. Round a disc it is two opposite quarters, a third
of the edge. It is a flag, not a prediction: a board's grain wanders. A
surface a ball or flat finishes over a slope is not noted, but it is read
([decision 0097](decisions/0097-cut-by-the-grain.md)): its edge runs level
round the tool, along the slope's contour, however the tool travels, and it
is against the grain where the fibres rise out of the slope ahead of it,
more strongly the steeper the slope. The app can colour the toolpaths by
it, and the analysis, `camcraft picture --color-by grain` and the JSON
report's `load.grain` say how far each finishing operation cuts with the
grain and against it, conventional and climbing.

### What cutting a metal asks

In a metal ([decision 0083](decisions/0083-metals.md)), from the same
reading, each move's power and torque are worked out, and how far it bends
the tool, from the metal's cutting force: its `kc1`, the force a square
millimetre of chip 1 mm thick takes, and `mc`, how fast that rises as the
chip thins, from published tool makers' tables (mild steel 1600 N/mm² and
0.23, annealed alloy steel 1775 and 0.24, pre-hardened 1800 and 0.24,
annealed tool steel 2450 and 0.23, aluminium 800 and 0.25, brass 740 and
0.26).

- The mean chip over the arc a tooth is cutting,
  `hm = fz (1 − cos φs) / φs`, `φs` the side's arc read from the stock
  (`cos φs = 1 − 2 ae / D`), and the cutting force there,
  `kc = kc1 · hm^(−mc)`.
- The power `Pc = ae · ap · vf · kc / (60 · 10⁶)` kW, the width `ae` the arc
  gives, the depth `ap` read, the speed `vf` there as the chips are (the
  machine's where it says how it moves, else the feed asked); the torque
  `Pc · 30 000 / (π n)` N·m.
- The force on the tool's side, the mean force at its edge, `2 Mc / D`; the
  radial force, for which no source gives a figure, is left out, and so is
  the rise and fall as each tooth comes in and goes out.
- The bend at the tip, that force taken at the tip, as a cantilever of the
  tool's `stickout` (three diameters, or its flutes where longer, where it
  does not say): its fluted part, to `flute_length` or its shoulder, a rod
  0.7 of its diameter across, the shank above, carbide (600 GPa, as a tool
  that does not say its `material` is taken) or HSS (207 GPa).

A move whose side meets no stock cuts with its end alone: straight down,
its power is that of as much of the tool's end as the stock reaches, all
of a flat end and part of a point or a ball, at the speed down, its chip the
feed along the end's normal: all of it on a flat end, the bottom of a ball
and a bull nose's flat, and `fz · sin(point / 2)` on a drill's or a spot
drill's point, 0.86 `fz` at 118° and 0.71 `fz` at 90°; any other, as a ball
finishing a gentle slope, takes a skin and is not worked out, and the report
says for how long. Wood, a board and a plastic are given none of this: the
one figure for wood spans three times between along the grain and across it.
A tool that does not say its flutes, or an operation with no spindle speed,
has no power, as it has no chips.

The worked case, a 6 mm four-flute carbide tool in mild steel 3 mm wide,
9 mm deep, at 516 mm/min and 8 064 rev/min, asks 1.07 kW and 1.26 N·m, and
pushes the tool's side with 421 N; 18 mm out of its holder, its flutes
12 mm, it bends 0.042 mm.

After each operation's chips the run says the most power and where, its
torque and, where the machine says its power and a speed to rate it at, its
share of the spindle's there, the power half the time asks or less, and the most bend:

```text
rough: power at the feeds asked: most 1.70 kW, 2.71 N·m at 6000 rev/min, 68% of the spindle's torque there, at X8.690 Y-0.000 Z7.000; typical 0.30 kW; bends its tool up to 0.322 mm at X8.690 Y-0.000 Z7.000
```

(`fixtures/jobs/slotted.camcraft` in mild steel, its 6 mm tool given four
carbide flutes, 6 000 rev/min and 900 mm/min, on a spindle of 2.5 kW from
5 030 rev/min: the most is where its slot clearing cuts full width 5 mm
deep, and the tool, 25 mm out of its holder, bends 0.32 mm there, so CC252
notes it), and the checks note, never failing a job:

- **CC251**: the cut asks more torque than the spindle has at its speed,
  where the machine says its `power`: the most asked, what the spindle has,
  for how long of the cutting time, and the most power and where. There
  the spindle is likely to slow or stall.
- **CC252**: the tool bends more at its tip than camcraft's limit: 0.025 mm
  in an operation that leaves stock for a later one (radial or axial), and
  the job's `tolerance` in one that cuts to the part. No published limit was
  found; the figure is camcraft's own and may change. It says how the tool
  was taken, and what bends it less: less stick-out, a shallower or narrower
  cut, a slower feed.
- **CC253**: the surface speed at the tool's edge, `π D n / 1000` m/min, is
  outside the band published sources give a tool of its material in the
  metal (carbide in mild steel 30 to 168 m/min, HSS 30 to 37; the decision
  gives every band). It says the speed, the band, and the spindle speeds
  inside it, those the machine turns at where it says; where the machine
  cannot reach the band at this diameter, or, with no machine, no whole
  rev/min lies inside it, it says so instead. A drill, a spot drill among
  them, is held to a drill's band (HSS in mild steel 15 to 44 m/min,
  carbide 80 to 120), and the note says it is a drill's.

CC253 is checked on every run of a job in metal; CC251 and CC252 where the
run read what the tool met (the app's runs, and `--chips`).

### Does the path make sense

From the same reading, each operation's path is measured for what a person
checking it would ask about ([decision 0058](decisions/0058-does-the-path-make-sense.md)).
The app shows every measure as a figure; where the job's own settings or
the measure's own definition give a limit, the checks note it past that.
A note never fails a job, never stops a program being posted, and moves no
program. Each note names its worst move, which the app goes to.

- **Entries** (CC241): each helix or ramp entry that meets the stock, what
  it took, against the tool's own body sunk straight down from the highest
  stock under the entry to its foot. An entry opens room for the tool;
  one that took less than the tool itself went down where the stock was
  already cut away. Straight plunges are left out: a plunge always takes
  its own shape.
- **In air**: how long and how far each kind of fed move (cut, lead, link,
  ramp, helix, plunge, retract) goes through air. A figure only.
- **Above the stock** (CC242): how far each helix or ramp entry is fed
  down before it meets the stock, against `linking.safe_distance`, how far
  above the stock the job asks the tool to stop rapiding and feed. Noted
  past it by more than the reading can tell, a micron, and than the program
  can state, a step of its last place; the height is printed to as many
  places as tell it from the limit.
- **Lifts** (CC243): each lift up out of the stock, across and back down
  to where the tool comes back to it: the start of the first move after it
  that is not a plunge or a ramp, or partway down the first plunge or ramp
  that meets the stock, as the reading finds it. A plunge or ramp through
  air is part of the lift; one that meets the stock cuts from there on, and
  none of its cutting is in the lift. Whether going straight across, level
  at the higher of where it left and where it comes back to the stock,
  would have lowered nothing in the simulated stock as it stood when the
  tool left, and it rose further above that line than
  `linking.safe_distance`: one that rose no more went no higher than it had
  to. What such lifts take, up, across and down to where each comes back to
  the stock, is what staying down could have saved at most. Noted for
  each operation with any. One across below the stock's floor, through what
  holds the stock, is not one that could have stayed down, nor is one
  whose straight line across comes within a fixture's clearance.
- **Which side** (CC244): the time the tool cuts climbing, conventional,
  or both. An operation that finishes, all but those that clear stock
  (pocket, adaptive, facing), is read at the surface it makes, as the
  grain's figures read it, wherever a ball's, a bullnose's, a V-bit's or a
  taper's shaped end cuts: each wall it leaves at its side, else the ground
  where it touches what it leaves, and how the edge meets that surface as
  the tool goes. Climbing, the edge comes to the surface against the way
  the tool goes, pressing its fibres in; conventional, with it. On level
  ground the edge has no way along the surface, and a wall on each side, as
  in a slot, is met each its own way: both. Where only the tool's upright
  side cuts, as a flat cutter's going along, the side that cuts is the one
  that makes the wall, and it is read by its chip as below; a flat end
  makes level floor, which has no side. An operation that clears,
  where the chip is the point, is read from where what it takes lies: where
  a ball's, a bullnose's or a V-bit's end cuts, the side most of what that
  end cuts lies on; where only the tool's side cuts, as a flat cutter's
  going along, the side its stock is on; with the spindle turning
  clockwise, as `M3` turns it, the right is climb, a tooth meeting the
  stock where its chip is thickest and leaving it at the wall, and with
  a tool whose spindle turns counter-clockwise (`spindle =
  "counter-clockwise"`), the left. Noted where an operation is asked to cut
  one way and a pass, a run of cuts, spends more than half its cutting the
  other way, what it cuts on both sides or ahead counting as not. A pass
  laid whichever way the one before it left the tool, as the lines of a
  grain finish go back and forth, is not held to the way asked and is not
  read for it: the way asked is its turns'.
- **Turning back**: consecutive cutting moves whose ways differ by
  more than a right angle, counted by the kind of move turned into, and how
  much longer cutting moves take on the machine than at the feeds
  asked. A figure only: an offset pocket turns back at every ring by design.
- **A finish asked to rough** (CC245): how far an operation finishing a
  surface (one that does not clear stock and follows the part down)
  cuts deeper than half its bit and than all of it. Noted where it cuts deeper than all of it. What a roughing leaves
  is not measured here.
- **Entry feeds** (CC246): the share of an operation's cutting time fed
  at its ramp or plunge feed. Noted past half: the slow feed is doing most
  of the work. A drill is left out: its plunge is its cut.

## Checks

`camcraft_session::checks` is one list, printed by the command line and shown in
the app. The gate is "no failures": what the list calls a failure and what refuses
to post are the same thing by construction.

Checks are re-derived from the path and the exact part where they can be, rather
than echoing the engine's own report: the rapid check lowers the job's cutter along
every rapid onto the mesh, and does not consult the clearance the linker planned
with.

A finding says its lengths, places and feeds in the job's unit (`unit`), as the
app's fields do: in a job in millimetres a length to the places it has always had
(`0.412 mm`) and a place to three (`X12.000 Y40.000 Z-3.000`); in a job in inches
a length to one place more (`0.0162 in`), a place to four
(`X0.4724 Y1.5748 Z-0.1181`), a feed in in/min and a speed at the tool's edge in
ft/min. An operation's own warnings are said the same way.

| Code  | Level | What it means |
|-------|-------|---------------|
| CC101 | fail | The toolpath has a gap between cuts with no planned move, so it cannot be run: a fault in camcraft |
| CC102 | fail | A rapid move goes through the model, further than a negative stock to leave cuts past it |
| CC103 | fail | A plunge or a lift moves sideways instead of straight down or up |
| CC104 | fail | A move has the wrong kind of feed: a cutting move without a feed rate, or a rapid move with one |
| CC105 | fail | A cutting move plunges deeper at once than the tool may take |
| CC106 | fail | A rapid move goes through the stock, or the program starts or ends below the top of the stock as it stood |
| CC107 | fail | The program cuts into the model: the simulated stock is below the model somewhere |
| CC108 | fail | The tool's shank, its holder or the spindle nose hits the stock |
| CC109 | fail | A sheet has no room for a copy of a model, or its models could not be laid out |
| CC110 | fail | A model sticks out above or below its sheet |
| CC111 | fail | The tool comes too close to a face it is to keep clear of |
| CC112 | fail | The tool cuts into the model, checked against the model itself |
| CC113 | fail | A grain finish cut nothing: the stock does not say which way its grain runs, or is a metal, which has none, or the setup's places stand its grain different ways |
| CC114 | fail | A grain finish cut nothing: its steep ground is no ring round gentler ground, saying where |
| CC115 | fail | Adaptive clearing stopped a level early, at its limit on work |
| CC116 | fail | The setup starts from the stock of a setup that did not pass its checks |
| CC117 | fail | The tool, its shank or holder, or the spindle nose comes too close to a fixture on some move, or the program starts or ends below the height that clears the tallest fixture |
| CC118 | fail | The spindle speed is one the machine's spindle cannot turn at |
| CC119 | fail | The tool turns counter-clockwise on a spindle that cannot reverse |
| CC120 | fail | The operation goes straight down into the stock with a tool that does not cut at its centre: where first, how deep at most, what to change |
| CC121 | fail | An operation cuts a model loose from the stock, and nothing holds it then: no tab, no web, no fixture; a note instead where the setup says its stock is held down from below. Names the operation, the models and where |
| CC122 | fail | There is no room on the line a block turns about for the two pin holes a setup turned over is located on, or the holes are deeper than the tool's flutes: how far apart they must be and what is free, or how deep |
| CC201 | warn | In places, the toolpath could not follow the model as closely as the tolerance asks |
| CC202 | warn | Plunges that do not start above the surface |
| CC203 | note | Passes stop at a sudden step in the model's surface, as they do at upright walls |
| CC204 | note | Passes broken at a wall or a steep face, the tool lifting and going back in |
| CC205 | warn | A clearing operation found nothing to clear |
| CC206 | note | Stock is left more than 1 mm above the part (in a metal, two simulation cells or 0.1 mm): how much, and the largest places, each where and how tall; beside a steep wall, above the highest the part comes within the check's reach |
| CC207 | warn | Areas of a profile, pocket or facing not cut, as the Bottom is not below the Top there; or floors picked for a pocket or a 2D adaptive left, as the tool is too wide for them: how many |
| CC208 | warn | Adaptive clearing left an area uncut, with no room to go down into it |
| CC209 | warn | A finishing operation found nothing to finish, and why |
| CC210 | warn | A scallop's, 3D spiral's or morphed spiral's grid was made coarser to keep within its memory limit |
| CC211 | note | No longer raised: scallop cuts every slope (decision 0035) |
| CC212 | warn | Points of a scallop's area could not be reached from its edge, and are not finished |
| CC213 | warn | A morphed spiral's turns are further apart than the stepover |
| CC214 | note | Pieces of a morphed spiral cut in rings, where the boundary curves in too much for one spiral |
| CC215 | note | Contour or ramp points that could not be pulled onto the model, left clear of it |
| CC216 | note | The tool's shank and holder were checked with a guessed length or size |
| CC217 | note | Only the tool's shank was checked: there is no holder or spindle nose to check |
| CC218 | warn | A bore or circular left a core standing in a hole |
| CC219 | note | A slot is wider than the tool, so its walls are left |
| CC220 | note | Stretches of a trace steeper than its maximum angle left out |
| CC221 | warn | A 2D chamfer is lifted in places to keep its clearance, so it is narrower there, or left out where the tool has no room beside the model |
| CC222 | note | A bore's or circular's passes past a hole's middle left out |
| CC223 | warn | An engraving cuts into the model, where its shape is sunk less deep than the V-bit goes |
| CC224 | warn | A thread's lead-in goes below the bottom of a hole |
| CC225 | warn | The layout or a sheet holds models this setup does not cut or check |
| CC226 | warn | The tool cuts into the stock it was to leave on the model |
| CC227 | warn | A 3D spiral turns sharply where it crosses an edge of the model |
| CC228 | warn | A 3D spiral's turns are further apart than its stepover |
| CC229 | warn | Pieces of a 3D spiral's turns could not be joined into it, and where the first is |
| CC230 | note | A 3D spiral cut in pieces by the check that keeps it out of the model |
| CC231 | warn | A 3D spiral goes back round its middle, and where it first does |
| CC232 | warn | The surface a scallop's or 3D spiral's tool tip follows has a hole in it |
| CC233 | note | Places where the edge of a scallop's or 3D spiral's ground was found only roughly |
| CC234 | note | No longer raised: a 3D spiral's turns are found from its blend's slope, with no search that can stop short (decision 0128) |
| CC235 | note | Bands of a 3D spiral blended before its surface was fully tidied (every edge flipped to Delaunay) |
| CC236 | note | The cuts go well under the feed they ask for on the machine, and how much of them at under half of it |
| CC237 | note | Moves that ask for a feed faster than the machine can go, timed at its top speed |
| CC238 | note | An operation clearing stock spends more than a quarter of its cutting time making a chip thinner than the bit wants, where the edge rubs |
| CC239 | note | Full-width cuts deeper than half the bit's diameter, where the chips have no way out (a metal's own depth: one diameter in steel and brass) |
| CC240 | note | Walls cut by conventional milling 20° to 80° against the stock's grain, the longest stretch at least the bit's width |
| CC241 | note | Helix or ramp entries that go down where most of the stock is already cut away |
| CC242 | note | Helix or ramp entries that feed down more than the safe distance before they reach the stock |
| CC243 | note | Lifts that could have stayed down, as nothing in the stock was in the way |
| CC244 | note | Passes that do more than half their cutting the other way, climb or conventional, from the way asked |
| CC245 | note | A finishing operation cutting deeper than its whole bit |
| CC246 | note | More than half the cutting time at the ramp or plunge feed |
| CC247 | note | Adaptive clearing could not clear some places in its usual way, and used a fallback there |
| CC248 | note | Adaptive clearing left stock the tool could reach, level by level, with where and why |
| CC249 | note | An operation leaves stock to keep clear of the setup's fixtures: which it went round, how much of its passes were left out, which holes or features were not cut |
| CC250 | note | The tool asks for coolant the machine does not have |
| CC251 | note | A cut in a metal asks more torque than the machine's spindle has at its speed, and for how long |
| CC252 | note | A cut in a metal bends the tool at its tip more than 0.025 mm leaving stock, or the job's tolerance cutting to the finished shape |
| CC253 | note | The surface speed is outside what a tool of its material wants in the metal, a drill's range for a drill, and the spindle speeds inside it |
| CC254 | note | In a metal, the tool asks for coolant other than the metal wants for a tool of its material, and why |
| CC255 | warn | Use grain direction is on, but the stock gives no grain in the setup (none given, a metal, or the setup looks at a side of it), so it changed nothing |
| CC256 | warn | The tool goes below the bottom of the stock, into what the stock stands on, where nothing in the job asks it to: how deep, how much and where |
| CC257 | warn | A setup posted in several programs on its machine, a later one zeroed on the top an earlier one cut some or all of away: which programs |
| CC258 | warn | Stock is left where the model has a hole, slot or gap narrower than every tool of the setup: how much, and the largest places, each where and how tall |
| CC259 | warn | A layout's tabs hold less than half the height asked of them in the stock the setup leaves: how many, how much they hold, and where the first is |
| CC260 | warn | An outline is too short for a tab, so no tab holds it: how many |
| CC261 | warn | A fixture stands where the stock under it was cut away, by an earlier setup this one starts from or by an operation: how much of it presses on nothing, and how much on stock thinner than half the stock's thickness |
| CC262 | note | The setup's operations are cut tool by tool in an order other than listed: each moved up, the one it now comes after, how many fewer tool changes, and the whole order |
| CC263 | warn | A pin hole, or a pin a setup turned over is located on, would meet a fixture: where |
| CC264 | warn | The machine's tool table does not have a tool of the program under the number the program uses: it holds another cutter there, or does not have the tool |
| CC265 | warn | An operation of a setup located on pins cuts over a pin: the lowest Z it goes to there, below which every pin must stand |
| CC266 | warn | An operation was given settings it does not use: each, by its name in the app and in the job file |
| CC299 | warn | A warning from reading a model file |

**CC206** is the setup's: what stock stands more than 1 mm over the part
(in a metal, more than two simulation cells or 0.1 mm, whichever is more, and
it says which) when its operations are done, whoever left it and why, as the simulator finds
it. It counts stock an operation was to leave thicker than that, and the
fillet a facing keeps in a corner between two held sides, as it counts a
corner no cutter reached. It says how much in all, in square millimetres of
the part seen from above, and, for the four largest places, each one's area,
where it is (the least and the greatest X and Y of it) and how tall, so it
can be found on the part. It is judged as CC107 is,
across as well as down, within the same reach: beside a steep wall, where the
part within the reach stands more than 1 mm above a column, the column is
measured from the highest the part comes there, since a cell straddling the
top of the wall holds the wall's height while its own is a point down the
face; elsewhere from the column's own height. Stock above the wall's top,
or wider than the reach, is still counted; stock within the reach of a
steep face, at its top or in a fillet at its foot, is not.

**CC258** warns of stock left where the part has an opening, seen from
above, that no tool of the setup fits into
([decision 0110](decisions/0110-stock-in-openings-and-tabs-that-hold.md)).
No column of the part is under such stock, so CC206 cannot see it. The
check reads the narrowest tool of the setup's operations and of the setups
it starts from, leaving drills out, since a drill cuts only its own round
hole. Three kinds of opening count. The first is a hole or window through
the part that the tool does not fit into at all. The second is a gap or
neck between two separate pieces of the part, such as two models a few
millimetres apart. The third is a notch that goes further in than the
tool's radius past where the tool reaches. The rounded corner a tool
leaves in any inside corner does not count, nor does anything left where a
tool fits: a slug a cut-out frees from a window, or the waste round the
part. On a very large sheet it is worked out on coarser cells, up to about
0.7 mm across on 4 by 8 ft, and can miss an opening narrower than two of them.
Stock counts when it stands more than 1 mm (a metal's own limit, as
CC206's) above the part's bottom, or the stock's bottom where that is
higher. The check is made in the setup that finishes the stock: a setup
that another setup starts from is not checked, and the last one is,
against the stock all of them left. It says how much in all, and for the
four largest places each one's area, where it is and how tall. The picture
(`camcraft picture`) colours that stock as it colours stock left on the
part.

**CC259** warns of a setup whose layouts' tabs hold less than half the
height asked of them. For each tab it reads the stock standing between
the tab's bottom and its top, in the stock as the setup leaves it, a
mean over the tab's width, at the place in the cut that frees the part
where the least is left: a tab cut half through from its side holds as
one cut down to half its height does. A drilling through a tab, or stock
thinner than the tab is high, leaves it standing in less stock or in none,
and the part may come loose. Every setup that holds the layout leaves the
same tabs, so a block cut from both sides keeps them through both. It says how many tabs hold too little, the most any of
them holds, the height asked, and where the first is.

**CC261** warns of a fixture standing where the stock under it was cut
away. A fixture's foot is where it stands over the stock as bought, read a
cell in from its edge, in the stock as the setup starts and after each
operation. It rests on the highest stock under it: a column with no stock,
or none within a millimetre of that, is air under it, and one whose top
piece of stock is thinner than half the stock's thickness as the setup
starts is a thin web. It says, the first time either is found, how much of
the foot is over each and the thinnest web. As every operation keeps clear
of the setup's fixtures, the stock under one is cut only by an earlier
setup this one starts from, so it is said of the setup as it starts.

**CC262** notes a setup cut tool by tool (`group_by_tool`, [Cutting tool by
tool](#cutting-tool-by-tool)) in an order other than listed. It names each
operation cut before one listed before it, with the one it now comes after,
and says how many fewer times the tool is changed; its detail gives every
operation in the order cut. A setup cut as listed, with the key or without,
gets no CC262.

**CC227** to **CC231** and **CC235** are each of one spiral. Where
a 3D spiral cuts more than one, one for each separate piece of ground, each
finding says which, "spiral 2 of 3: …", in the order they are cut; a grain
finish's say which steep ring too where it has more than one. CC230 counts
the pieces one spiral was broken into, so two whole spirals are not two
pieces.

**CC247** and **CC248** are adaptive clearing's own
([decision 0066](decisions/0066-adaptive-clearing-without-hacks.md)). CC247 names
each guard, cap or fallback that changed the path, a pass ended going round on
the spot, a way round given up at a cap, a start given up, a pass end left
against the stock with no room to stand off and the like, with how often
and where it was first hit: where it is, the part or the load is one adaptive
clearing does not clear as it is meant to there. CC248 tells what the tool
could reach and left, worth a pass by the job's tolerance (wider than it) and
thicker than the radial stock the operation is to leave: how much in all, and
on each level, for each reason some was left, how much, how wide at its widest,
measured to the job's tolerance, a point in it, and the reason: it is
narrower than the tool and no pass along it took any, or taking it would go
over the load limit; no room was found to go down to it; cavities are not
machined; or a bound on the level's work was reached. The pieces
it left no thicker than that stock, which the finish is asked to take off the
part anyway, are told apart, how many and how much, and are not counted as
left. Neither fails a job.

**CC118**, **CC119** and **CC250** hold each operation to what the machine
its setup is cut on says of its spindle
([What its spindle does](#what-its-spindle-does)), and are only run where it
says. CC118 fails a spindle speed, the operation's own or else its tool's,
faster than `max_rpm` or slower than `min_rpm`: the machine cannot turn as
the program asks, so it is not to be run; it says the speed asked and the
speeds the machine turns at, to give the operation or its tool one of them.
CC119 fails a tool that turns counter-clockwise on a spindle with
`reverses = false`, and says to cut with a right-hand tool turning clockwise
or on a machine that reverses. CC250 notes a tool asking for flood or mist
coolant the machine does not have, and says what it has: the program still
asks for it as written, and the tool cuts without it.

**CC120** fails an operation that goes straight down into the stock with a
tool whose `centre_cutting = false`: such a tool has no edge at the middle of
its end and breaks. It is read from the path as made: the run reads the
stock under the inner half of the tool's diameter as each move steeper
than ten down to one across cuts, so a plunge into air, or into a hole an
earlier operation cut, passes, and one less deep than the job's tolerance is
not counted. It says where the first is, how deep the deepest went, and what
to change: to enter by helix or ramp (Entry & travel, Entry), or, where no helix or
ramp had room, to clear room first with a smaller tool, or to cut with a tool
that cuts at its centre. Checked again without a run, it cannot read the
stock, and takes every move straight down to be into it, saying so. A
tool that does not say whether it cuts at its centre is not checked.

```toml
[tools.rough]
kind = "flat"
diameter = 10.0
centre_cutting = false
```

**CC121** fails an operation that cuts a model loose
([decision 0123](decisions/0123-workholding-checks.md)). The stock is read
before the setup's first operation and after each, as the simulation leaves
it, and split into pieces: stock joined to stock through the columns of the
simulation's grid beside it, where the two overlap by more than the job's
tolerance, so a tab, a web left under a cut or a bridge keeps them one
piece and a cut through the stock parts them. A piece is held where it
reaches the edge of its block, as the block stands when the setup starts,
beside the models and not under them: the stock round the parts, held
however the stock is held. A piece a fixture stands on or against is held
by it. Any other piece with a model in it, two millimetres square or more,
is loose, and the operation after which it first is is the one failed,
naming the models in it and where, at the cut nearest it. A part freed only
by the last pass of the last operation still fails: the tool goes on
cutting beside it, and lifts out past it, with nothing holding it. Waste
with no model in it, a slug cut from a window, is not said; nor is a part
already loose when the setup starts, freed by an earlier setup and held now
by whatever holds the stock. Where the setup says its stock is held down
from below (`held_from_below`, [Fixtures](#fixtures)), the same is a note,
and the program passes.

**CC122** fails the operation boring the holes for the dowel pins a setup
turned over is located on
([decision 0125](decisions/0125-locating-a-block-turned-over.md),
[Locating a block turned over](#locating-a-block-turned-over)) where
there is no room for them on the line the block turns about, saying how far
apart they must be and which stretches of the line are free; or where they
are deeper, through the block and into the spoilboard, than the flutes of
the tool boring them (`flute_length`), where the tool says. The holes are
never put on a model: where no place on the line is clear of every model,
it is this. The setup located on them fails CC116 as it starts from one
that failed.

**CC263** warns of a pin hole that would meet a fixture of the setup that
bores it, coming within the fixture's clearance of it seen from above, said
of the operation boring it; and of a pin standing where a fixture of the
setup located on it is, said of that setup. Move the fixture clear of the
line the block turns about.

**CC264** warns of a tool a program uses under a number that is not its number in
the machine's tool table: the table holds another cutter there, has the tool under
another number, or has neither. It names both cutters and says to load the tool
before running. It is said of the setup, and only where the table has something in
it and the post's control uses the number
([Tool numbers on each machine](#tool-numbers-on-each-machine)). It is worked out
from the job as it stands, so it changes with the table and the numbers and the
setup is not generated again.

**CC265** warns of an operation that cuts over a pin its setup is located on
([decision 0144](decisions/0144-what-a-job-is-told-it-does-not-do.md)). The
toolpaths do not keep clear of the pins, and the job does not say how high
they stand. So the check reads every move of the setup's operations against
the pins' circles, widened by the tool's radius, and says the lowest Z each
operation goes to over each pin, and how far that is above what the stock
sits on. Every pin must stand lower than that. Where an operation goes to the bottom of
the stock there, no pin can stand: keep it away with its boundary or its
heights. It is said once for each operation, and not of one that stays above
the stock or clear of the pins, nor in the setup that bores the holes.

**CC266** warns of settings an operation was given that its strategy does
not read, such as a fine stepdown for a contour
([decision 0144](decisions/0144-what-a-job-is-told-it-does-not-do.md)). Its
cuts are the same without them. A shaft and holder mode its cuts do not take
still keeps its moves between cuts clear, and is said so. *Read by* in
[Every operation setting](#every-operation-setting) says which operations
read each. Only what a person gave is named: not a value the app or a file's
default gives a new operation, and not a setting a tool's preset can write
(the feed, ramp feed, ramp angle, stepover and stock to leave), since
nothing in the job says which of the two wrote it.

**CC257** warns of a setup posted on its machine as one program for each
operation or each tool, where a later program is zeroed on the top of the
stock the setup started with and an earlier program of it cuts some or all
of that top away ([decision 0108](decisions/0108-the-stock-as-it-stands.md)).
Each such program says where Z0 is against the stock as it then stands, and
how to set Z on it: on what is left of the top or on the bed, set to the
figure it gives, or on a corner still uncut. Set as before, on what is
left of the top, Z0 would be as far too low as the top was cut down, and
every cut of the program as much too deep. It names the programs. Posted
as one program, the setup is zeroed once, before anything is cut, and has
no such warning.

**CC256** warns of an operation whose tool goes below the stock's bottom,
into the bed, a spoilboard or whatever the stock stands on, where nothing
in the job asks it to
([decision 0104](decisions/0104-nothing-below-the-stock-unasked.md)). Two
settings ask for it. A Bottom given below the stock's bottom asks for it,
as a cut-out's does to go through the stock. A drilling's `break_through`
asks for it too, for a hole through the part. Down to that depth the check
says nothing, and the drilling says itself how far its holes go below the
stock's bottom. The check reads the path itself, every move of it, and an
arc by its lowest point. A move counts once it is deeper than the job's
tolerance, or a hundredth of a millimetre where that is less. It says how
deep the tool goes, about how much of the path is down there, and where the
first such move goes. It is a warning, not a failure, since the stock may
stand on a spoilboard or on parallels that the job does not know of. Look
at the path there, and give the operation a Bottom no lower than the
stock's bottom.

**CC254** notes, in a metal, a tool asking for coolant other than the metal
wants for a tool made of what it is (its `material`, carbide where it does
not say, and the note says so): flood or mist on carbide in steel, where
water on a hot edge cutting on and off cracks it; aluminium cut dry with
carbide, or without flood with HSS, where it smears on the edge and clogs
it. Brass takes anything, and HSS in steel, for which no source was found,
is not checked. The program runs as written.

**CC251**, **CC252** and **CC253** are what cutting a metal asks of the
spindle and the tool ([What cutting a metal asks](#what-cutting-a-metal-asks)):
notes, since each figure rests on published averages and on what the tool
and machine say, and a person is better placed to judge the cut than a
check. A job in wood, a board or a plastic is given none of them.

**CC249** says, for each operation a setup's fixtures changed, what they
made it leave ([decision 0080](decisions/0080-fixtures.md)): for each
fixture by name, that the operation went round it (the clearings, where the
fixture's own reach took something out of the room they had), how many
millimetres of its passes were left out within its clearance (the
operations that cut out), and each hole, slot, shape or chamfer round a hole
that was not cut, with where it is. An operation no fixture changed says
nothing. It never fails a job: a clamp is where the person put it, and what
it keeps the tool from is left on purpose. What is left stands in the
simulation, and CC206 counts it where it is on the part.

**CC115** fails a job whose adaptive clearing ended a level on a bound on its
work: 50,000 passes, 20,000,000 steps, or 64 passes in a row that cut
nothing. Such a level stopped short of what it is for, and its program is
not to be run; the check says how much the tool could reach it left, and
where.

**CC116** fails a setup that starts from what another left (`starts_from`)
when that setup, or any setup it starts from in turn, did not pass its own
checks. The setup still runs and can be played back, but it is planned and
checked against stock that is not to be cut as it stands, so its program
is not to be run and is not posted; the check names the setups to make pass
first. A setup that starts from fresh blocks has no CC116.

**CC106** refuses a program that rapids through the stock, as the simulator
finds cutting the program into the stock as it stood before the operation;
and one whose first move or last is lower than the highest the stock stood
before it, less the tolerance, since the machine goes across to the first
and from the last at their height from and to wherever it is, over stock
nothing has cut. Passing, it says the height it comes and goes at, and the
stock's top.

**CC117** refuses a program that brings any of the tool within a fixture's
clearance ([Fixtures](#fixtures)), and is only run where the setup has
fixtures. Along every move the program makes, as it is posted, rapids,
links, leads, plunges and cuts alike, the cutter and the rest of the tool,
grown all round by each fixture's clearance less the tolerance and the
smoothing tolerance, must keep out of the fixture, which is asked exactly
along a straight move, and along an arc as CC112 asks one. The first move
and the last must be no lower than every fixture's top and its clearance,
since the machine goes across to the first and from the last at their
height. It names the fixture, the first move that comes within its
clearance, where, and how far inside, and the deepest. It reads the moves
as posted and nothing of how they were made, so it holds whatever made
them. The clearings, which plan round a fixture with the same tool grown by
the same clearance, pass it; the other operations still fail it where a
fixture stands in their way.

**CC112** is the check that refuses a program that cuts into the part. Along
every move the program feeds on, as it is posted, the job's cutter shrunk all
round by the tolerance and the smoothing tolerance must keep out of the part as
the setup means to leave it, which is asked exactly, triangle by triangle, with
nothing sampled. Nothing
about it depends on the simulated stock: a feature narrower than three cells
of the stock's grid, or a cut a cell into a part's outline, is found as surely
on a full sheet as on a small block ([simulation.md](simulation.md#what-each-check-can-see)).
It names the first move that goes in, where, and how far past the tolerance:
how far the tool is into the part the shortest way out, sideways or down,
and how much too low it is to clear the part straight up, which beside a
wall is the wall's height however little the tool is into it. A
drilling operation whose drill is wider than a hole says so. CC107 stays a
second opinion from the stock. **CC226** says where an operation cut into
the stock it was asked to leave, its own or a group of faces' own: not a ruined
part, but not what was asked. A cut into the part on purpose is declared by the
job, never taken from what a strategy reports: stock to leave below nothing is
the operation's own tool, a 2D chamfer's bevels come from its picked edges, its
tool, its width and its tip offset, and a thread's from its picked holes and its
pitch diameter offset. Every operation of the setup may cut within them.

A sheet's checks are the setup's, once for each sheet it uses. CC109 says how
many copies of which model were left out and why: too large for the sheet,
inside its border, at every turn they may take, or each fitting alone but not
beside the others. It holds every model of the sheet, not only those the setup
machines, since a sheet that leaves a model out is not the sheet the job
describes. CC110 holds every copy placed to the sheet's thickness, to within the
tolerance, as the seat stands it.

A **plunge** is a continuous descent steeper than `PLUNGE_RATIO` (10:1) that falls
further than `max_cut_step`, measured over the whole run of moves, not move by
move; the app calls the setting *Largest drop while cutting*. Finishing breaks its passes there, and the gate refuses any that remain; the
checks and the app measure it the same way. Parallel breaks a pass where it
climbs as steeply that far too, since its passes may be cut either way; scallop
does not break a ring there but goes down from one ring onto the next along the
ring, as a ramp; a strategy whose passes stay on their levels (contour, flat,
pocket clearing, the 2D pocket, profile and facing) has no such drop of its own,
and the setting is how far a link that stays down may fall before it lifts and
how far it may go through stock standing above it. A drill's feed down is a
plunge, not a cut, and its moves are its own, so drilling has no
`max_cut_step` either: it is not shown, and a job that gives one keeps it as
written while its check uses the default. Adaptive clearing has no
`max_cut_step` of its own: its passes stay on their levels,
so it is not shown and not read, and its links and the check use the default,
0.5 mm.

## The command line

```sh
# Run and check every setup; nothing is written
cargo run --release -p camcraft-cli -- job examples/rail-jig.camcraft

# Then write its programs, each into its own folder, and record them in
# the job file (the example's program names no folder, so its files go
# beside it, and the file is written anew, without its comments)
cargo run --release -p camcraft-cli -- job examples/rail-jig.camcraft --post

# Or all of them into one folder
cargo run --release -p camcraft-cli -- job examples/rail-jig.camcraft --out out
```

`job` runs each setup once for each machine that cuts it, and once for no machine
where none does, and checks each run. Options:

- `--setup NAME` runs only that setup; give it more than once for several.
- `--machine NAME` keeps to that machine: only the setups it cuts are run, for it,
  and only its programs written.
- `--profile P` posts every program with `P` (a builtin name, or a TOML
  profile's path) instead of its machine's post. Only with `--post` or
  `--out`: given without either, it is refused.
- `--post` writes each program's files into its own folder, as its machine says
  ([Machines and programs](#machines-and-programs)): one for each setup, `<file>.<ext>`, one for
  each operation that was made, `<file>-NN-<operation>.<ext>`, or one for
  each run of operations with one tool, `<file>-NN-T<tool>.<ext>`, each with
  its machine's post and the setup's work offset there. It records in the job file what it
  wrote (each program's `posted`, and each file as `posted_file`), saving the
  file in this build's format; a file written with `--profile` is not the
  program's own, and nothing is recorded. It writes over a file only where
  the job recorded writing it and it is still as written
  ([Whose a file is](#whose-a-file-is)). Any other file where a program goes
  stops it: nothing is written, and each file is named with what it is. The
  names are checked before the run where they can be told, so a file in the
  way does not cost a run.
- `--replace` writes over those files. Only with `--post` or `--out`; with
  `--out`, which writes over what is there anyway, it matters only to a
  resumed program (`--from-operation`).
- `-o, --out DIR` writes every program's files into `DIR` instead of its
  own folder, and records nothing. It writes over what is there and
  removes nothing, since nothing says which files there are this job's. Not
  with `--post`.
- `--force` writes even though a check failed, and says loudly that it did.
  Only with `--post` or `--out`, as `--profile`.
- `--from-operation OP`, with `--setup` and `--post` or `--out`, writes in
  place of the job's programs one program that resumes the setup at operation
  `OP` (its name, or its number from 1), at the move `--from-move N` gives
  (from 0; its start when not given), named for where it starts
  ([decision 0124](decisions/0124-resuming-a-program.md),
  [the command line's report](command-line.md#a-program-that-resumes-a-setup-resumed)).
  It writes over a file of that name only where camcraft wrote it, or with
  `--replace`, with `--post` or `--out` alike.
- `--chips` reads the chip each tooth takes on every move and reports it, with
  CC238, CC239 and, where the stock gives its grain, CC240
  ([The chip each tooth takes](#the-chip-each-tooth-takes)), and in a metal
  what each move asks of the spindle and the tool, CC251 and CC252
  ([What cutting a metal asks](#what-cutting-a-metal-asks)),
  and whether each path makes sense, CC241 to CC246
  ([Does the path make sense](#does-the-path-make-sense)); it changes no
  program and makes the run longer.
- `--json` writes what was found to standard output as one JSON document,
  and nothing else there; the log goes on to standard error as without it,
  and the exit status is the same. `post` and `compare` take it too
  ([docs/command-line.md](command-line.md#results-as-json) says every key).
- `--threads N`, given to any command, works on `N` threads; left out, on as
  many as `RAYON_NUM_THREADS` says where it is set, else one for every core.
  The programs are the same, byte for byte, however many.

With `--post` or `--out`, every setup chosen passes, one that no machine cuts
too, or nothing is written, and every program is rendered before any is written: half a job's programs are
a trap on the machine. In the app each program is posted by itself. Two files of
one name are refused before anything is written: two machines cutting a setup
into one folder must name its files apart (`file`).

`job` says first which camcraft saved the file, where it says, and, for a file
of an older format, which it was read from; the file itself is left as it is
unless `--post` records in it what it wrote ([Format](#format)).

A setup that uses an arranged sheet logs how it was laid before its operations,
so what was cut is on record: how many copies it placed of how many and how
much of its length they use, then each copy where it stands, the move of the
model's origin and its turn about Z, or why it was left out. From
`examples/sheet.camcraft`:

```text
sheet 'sheet': 5 of 5 part(s) placed, 336.1 of 520.0 mm used
sheet 'sheet': 'plate' copy 1 of 3 at (60.420, 80.794, 0.000), turned 90°
sheet 'sheet': 'plate' copy 2 of 3 at (173.260, 80.794, 0.000), turned 90°
sheet 'sheet': 'plate' copy 3 of 3 at (286.100, 80.794, 0.000), turned 90°
sheet 'sheet': 'block' copy 1 of 2 at (60.420, 199.119, 0.000), turned 0°
sheet 'sheet': 'block' copy 2 of 2 at (173.260, 199.119, 0.000), turned 0°
```

A part of one copy is named alone; a copy left out says why (*there is no room
left for it*, or *it does not fit inside the border at any turn it may take*).
A sheet that cannot be arranged stops the run, saying why.
The app's Post goes through the same code (`camcraft_session::plan_posting`), so
the two write the same files under the same names, each program into its own
folder, and record what was written as `--post` does.

`post` writes a single finishing operation described with flags (`camcraft post --help`):
any 3D finishing strategy that needs no picks, `--strategy parallel` unless another
is named as a job names it (`scallop`, `3d-spiral`, `contour`, `ramp`, `flat`, `pencil`,
`spiral`, `radial`, `morphed-spiral`; its help lists `3d-spiral` and `contour`, the two reviewed, first
and marks the rest *(untested)*, every one taken alike; not the grain finish, which
needs a stock's grain), each with its own defaults, and a ball, flat or bullnose cutter
(`--tool bullnose --corner 0.5`); `--stepdown` sets contour's and ramp's levels,
1 mm apart unless given.
It builds a one-operation job and goes through the same `run_setup` as `job` and
the app, so there is exactly one engine path; its one operation is one
program, written where `--out` says. `crates/camcraft-cli/tests/one_path.rs`
parses every written program back into positions and compares them with the paths
`run_setup` produces in-process, move for move.

`compare` cuts any G-code program from the same stock as one of a setup's
operations and compares it with camcraft's own, operation by operation. It
writes nothing:

```sh
camcraft compare job.camcraft --setup top face=face.nc drill=drill.nc
```

It runs the setup (the job's first unless `--setup` names one), then cuts each
program given as `OPERATION=PROGRAM` from the stock camcraft had before that
operation, with the operation's tool, and prints what each program
does as read back (moves, arcs, distance fed and at rapid, minutes feeding,
plunges, the lowest it goes), how much each removed and left on the part, the
gouges the run's own check finds in each, and how the stock left differs, column
by column, with a map of where. Columns within `--tolerance` of each other (the
job's tolerance unless given) are alike. A program given is read as a
Fanuc-style controller (Masso, Haas, Centroid) reads it.

`picture` draws a setup as a run leaves it, as a PNG file, with no window
and no graphics card: the stock, coloured where it is left over or cut
into the part, the paths, the part and the stock's box, from above, a side,
the front right corner or underneath, with a legend and a scale bar. It
writes nothing else
([docs/command-line.md](command-line.md#a-picture-of-a-setup)):

```sh
camcraft picture examples/rail-jig.camcraft -o rail-jig.png
camcraft picture fixtures/jobs/two-sides.camcraft --setup bottom --view top --below -o under.png
```

Exit codes: `0` clean, `2` ran with warnings worth reading (an operation's
or a model's, not a check's at warning level) or, with `--force`, wrote
programs that failed a check, `1` a check failed (and, with `--post` or
`--out`, nothing was written). A usage error ends `2` too
([docs/command-line.md](command-line.md#results-as-json) says each exactly).

### What a model measures

A model's measures help you choose a tool before anything is made. `job` and
`post` log them for each model, and the model's panel in the app shows the
same lines as rows, under *Measured from above*. With `--json`, the report gives the same
figures under `models`. [docs/command-line.md](command-line.md#a-model-models)
lists its keys, and [decision 0100](decisions/0100-a-models-measures.md) says
how they are found. Each model is measured as it lies in the job, turned and
scaled as the job says, and seen from above, as the tool comes down.

- **Tightest wall corner.** A round corner between two walls has a radius.
  A tool with a larger radius cannot cut that corner fully. The line gives
  the smallest radius and how many corners have it.
- **Sharp wall corners.** These are corners between two walls with no
  rounding. No round tool cuts them square. The line says how many there
  are.
- **Floor corners.** The corner where a wall meets the floor is sharp or
  rounded. A sharp one needs a flat end to cut it square. A rounded one
  fits a round end of that radius or less.
- **The tightest hollow curve.** A curved surface that is no corner, such as
  a bowl's side, fits any round end up to this radius. The line is there only
  when the model has one.
- **The smallest hole.** A hole is a round bore that goes all the way round.
  The line gives the smallest one's diameter, how many holes there are, and
  whether they go through. A hole is not counted as a corner.
- **The deepest pocket.** A pocket is where water poured from above would
  stand. Its depth runs from the lowest point of its rim, where it would
  overflow, down to its bottom. Its width is the widest circle that fits in
  its deeper half. A hole that stops short of the bottom is a pocket too. A
  hole through the model, or a slot open at one side, holds no water and is
  no pocket.
- **The lowest point.** This is how far the lowest point seen from above is
  below the top. It says how far a tool must reach, open sides and all.

Only corners a tool coming down from above can reach are counted.

`camcraft job examples/rail-jig.camcraft` logs this for its model:

```
sled_base: Tightest wall corner: radius 2.54 mm, 44 of them
sled_base: Sharp wall corners: 1
sled_base: Floor corners: sharp in places, elsewhere rounded, radius 1.27 mm
sled_base: Smallest hole: 3.17 mm across, 12 holes, all through
sled_base: Pockets: none
sled_base: Lowest point: 58.17 mm below the top
```

Its pockets go right through it, so they hold no water and are no pockets.

A STEP model's corners and holes are read from its exact faces. An STL
model's are estimated from its triangles, and so are those of a STEP face
that came without an exact shape. An estimated figure says "about". On the
repository's parts, the estimates came within 0.1 % of the exact radius. A
small rounded corner made of few triangles can be missed. A pocket's depth
is exact where its floor and rim are flat. Its width is measured on a grid of
0.25 mm, and a very large model is measured on a coarser grid.

## Machines and programs

A job has a `[[machine]]` for each machine it is cut on, and each holds its
programs ([decision 0136](decisions/0136-machines-and-their-programs.md)). A
program is one setup cut on that machine: the work offset it is cut at, where its
files go and how they are named, and the operations it does. Its text is the
machine's post's ([decision 0081](decisions/0081-the-post-is-the-machines.md)).

```toml
[[machine]]
name = "Shop router"
files = "per-setup"

[machine.spec]
post = "masso"

[[machine.program]]
setup = "top"
wcs = 54
folder = "nc"
file = "top"
operations = ["rough", "finish"]
posted = "9f2c…"
```

- `name`, unique among the job's machines. It decides nothing written.
- `[machine.spec]`, what the machine is, as the machine library holds it: its
  `post`, and its spindle, nose, motion and tool table
  ([Shank, holder and machine](#shank-holder-and-machine), [Posts](#posts)).
  A machine that says nothing but its `post` is, to a run, its checks and its
  programs, no machine at all; one that says nothing else but its
  `tool_table`, `tool_numbers` or `given_numbers` is no machine to a run and
  its checks, but for CC264, and its programs differ only in the numbers they
  post.
- `files` (`"per-operation"`): `"per-operation"`, a file for each operation
  that was made, `"per-setup"`, one for the whole setup, or `"per-tool"`, one
  for each run of operations with one tool
  ([One program per setup, per operation or per tool](#one-program-per-setup-per-operation-or-per-tool)).
- `auto` (off): whether the app posts each of its programs as soon as the
  program's setup has been generated for the machine and passed its checks, and
  the job has changed since it was written, or it never was. Never where a check failed.
- `[[machine.program]]`, each of its programs, in order:
  - `setup`, the setup it cuts, one of the job's, listed once;
  - `wcs` (54), the work offset it is cut at on this machine, 54 to 59;
  - `folder`: where its files are written, relative to the job file or
    absolute; the job file's folder where left out;
  - `file`, what its files are named after (letters, digits, `-` and `_`);
    the setup's name where left out, each character but a letter, a digit or
    `-` made `-`, so a program named after a setup is named as it always was.
    Two programs' files may not be named alike in one folder;
  - `operations`, the operations it writes, by name, in the setup's order
    whatever the order here; every operation where left out, those added later
    too;
  - `posted`, written by `camcraft job --post` and the app's Post: the
    fingerprint of what decided its files when they were written;
  - `[[machine.program.posted_operation]]`, written with `posted`: for each
    operation its files held then, in the setup's order, its `name` and its
    own `fingerprint`, of the operation alone and the tool it names (but for
    which library tool that is). Where the setup's fingerprint differs later,
    they tell which operations changed, were added, were taken out or were put
    in another order, or that none of them did, after the job is opened again
    too. A job posted before they were recorded has none, and says only that
    the setup changed. Added in 0.20.0, in format 3: 0.19.1 and the builds
    before it do not read a job that holds them.
  - `[[machine.program.posted_file]]`, written with `posted`: each file written
    then, its `name` in the program's folder and its `content`, the
    SHA-256 of the bytes written ([Whose a file is](#whose-a-file-is)).
    `posted_file = []` says a posting wrote no file. A job posted by 0.24.0
    or earlier has none. Added after 0.24.0, in format 5: 0.24.0 and the
    builds before it do not read a job that holds them.

**What decides a program's files** is fingerprinted, a SHA-256 over it written
out canonically: its machine's post (a built-in by its name and, above 1, its
[revision](#posts); a profile file by its content), its
machine (as it is, but for its name, its post, its tool table and its numbers; one
that says nothing else but its post as no machine) and `files`; its own `wcs`,
`file` and `operations`; the job's tolerance; the setup with its operations up to the last
one written (each one before it cuts the stock it cuts), and the diameter of
the narrowest tool the setup names where that is of an operation after it, as
the stock is simulated that finely; with *Group by tool* all its operations, as
the order is chosen over them all; the tools they
name, each its programs write under its number on the machine
([Tool numbers on each machine](#tool-numbers-on-each-machine)), the layouts
it holds, whole, their parts where they stand and their stocks, and each
model it is made from or a fixture of it is, by its file's content as it was
loaded, not its path or date, a box by its size; and each setup it starts
from, with its operations, their tools, its layouts and models, and the
machine its run is for. Not the camcraft that
posted it. A program is current when it has the fingerprint `posted` says and
each file it recorded writing is still as written; out of date when it has
another; and not posted when it says none. It needs no run: it is known once the job is read, its
models loaded and its files looked at, and while a model is not loaded, or
failed to load, it is not known (`camcraft_session::posting::fingerprint`).

### Whose a file is

A job records each file it writes: its name in the program's folder and
the SHA-256 of the bytes written (`posted_file`,
[decision 0112](decisions/0112-a-job-knows-the-files-it-wrote.md),
`camcraft_session::posting::on_disk`). From that record:

- **A program is up to date only where its files are the ones it
  wrote.** Where the job is as it was posted and a recorded file is missing
  or holds something else, the app shows *Not on disk* or *Changed on disk*
  and names the file, and `camcraft job` warns of it and reports it
  (`standing`, `not_as_posted`). What is in the folder is then not this
  job's program: another job wrote over it, this job did from changes that
  were not saved, or someone edited or removed it.
- **Posting writes over a file only where it is the job's own**: the job
  recorded writing it and it still holds what was recorded. A file that
  already holds exactly what would be written is not in the way either. Any
  other file where a program goes is in the way. The app asks, naming the
  file and what it is; `camcraft job --post` refuses, and `--replace`
  writes over it. *Post automatically* never replaces such a file and never
  asks: that program stops, says why in the log and on its panel, and is
  not tried again by itself until it is posted by hand or its folder or file
  name changes.
- **Two jobs in one folder** whose setups share a name, as every new job's
  `Setup 1` does, both want `Setup-1.nc`. The second to post is told the
  file is the first job's, most likely, and replaces it only on your word.
  The app names a new setup's files after the job too (`file`), so this is
  for older jobs: give each a folder of its own, or name the files apart.
- **A job saved as another file has posted nothing.** The file it was
  copied from keeps its record.
- **A job posted by 0.24.0 or earlier** has `posted` and no files recorded.
  It is taken, once, to have written the programs camcraft wrote that are
  named as it names its own, so posting it again asks nothing and records
  its files. Until then it stands by the job alone, as it did.

**A setup is generated for a machine.** The machine changes the moves where an
operation keeps its shank and holder off the part (its holder mode is not
`off`) and where adaptive clearing feeds from the cut, and always the holder
and nose check, the times, the chips and what is checked against its spindle
(CC118, CC119, CC250, CC251). So a setup is generated once for each
machine that cuts it, and once for no machine where none does, and a program is
posted only from a run for its own machine. Two machines that each say nothing
but their post cut alike, but are two runs.

### Tool numbers on each machine

A tool is a cutter and has no number of its own. The number is the machine's:
`T3` is what its control knows a loaded tool by
([decision 0132](decisions/0132-tool-numbers-are-the-machines.md)). Three keys of
a machine say it:

```toml
[machine.spec]
post = "masso"

[machine.spec.tool_table.3]
id = "3f9a1c0e7b2d4a58"
name = "1/4 upcut"
shape = { kind = "flat", diameter = 6.35 }

[machine.spec.tool_numbers]
flat-6 = 5

[machine.spec.given_numbers]
drill-6 = 6
```

- `tool_table`, **the machine's tool table**: the cutter it holds under each
  number, one a number. It is set in the machine library, and a job's copy of the
  machine follows it. An entry is a library tool's `id`, its `name` there, and
  its `shape`: `kind`, `diameter`, and where it has them `corner`, `angle`,
  `tip_diameter` and `pitch`. A tool of the job is the entry's where it has the
  same `id`, or the same name in the library and the same shape. So the copies of
  a cutter that a library keeps for different materials all have its number, and
  a job posts the same with no library.
- `tool_numbers`, **typed for this job**: the job's tool, by name, then its
  number, on the machine's panel or by replacing a tool. The machine library has none,
  and following it keeps them.
- `given_numbers`, **given by the app** to the tools that have neither, and kept
  so that they do not change. They are apart from the typed ones so that loading a
  tool on the machine later takes effect.

A tool's number on a machine is the first of these that there is:

1. the number typed for this job;
2. the number the machine's tool table has it under;
3. the number it was given before, unless another cutter of the job has come to
   have it;
4. one above the highest number in the table and the job. The tools are numbered
   in the order the operations first use them, turned on or not, then the rest by
   name.

With no table and nothing typed, tools are therefore numbered from 1 in the order
they are used. `camcraft job` works out the last kind itself and writes nothing
for it.

Every program on the machine posts the tool under that number: its tool change
and length offset (`T5 M6`, `H5`), the list of tools at its top, and a file named
for the tool (`top-01-T5`). Nothing is generated again for a number: only what is
posted differs. A program's fingerprint takes the number of each tool it cuts
with, so it goes out of date when one of those changes, or the cutter
does, and not when something else in the table does.

**A program lists its tools at its top**, each once, in the order of their
numbers, and calls each what it calls it again where it changes to it: the tool's
`comment`, or its name in the job where it has none.

```gcode
(Tools)
(T3 - 1/4 upcut)
(T5 - 6 mm flat)
```

**CC264** warns where the machine's tool table does not have the program's tool
under the number the program uses it by. It is not given where the table is empty,
which means it is not in use, nor for a post whose control neither changes tools
nor looks up a length by number.

A job is refused where:

- a machine's `tool_numbers` names a tool the job does not have;
- a machine gives a tool the number 0, or has one under 0 in its table (T0 is no
  tool);
- two cutters that programs on one machine cut with have one number there, as
  a typed number can make them: the machine would load one and cut with the
  other's program. Give one of them another number.

These are refusals of the job, not checks of a run: none has a check code.

## Posts

A machine's `post` names a builtin profile (`masso`, `masso-inch`, `grbl`,
`centroid-avid`, `centroid-avid-inch`, `cutcontrol` or `cutcontrol-inch`, from
`crates/camcraft-post/profiles/`)
or a TOML profile file: in a job, found from the job's folder; in the machine
library, from the library file's folder, where it is best kept, or by where it
is on the computer. A machine taken from the library into a job names its
profile file by where it is on the computer. A program is posted with its
machine's. A profile is a dialect:
header and footer (where `{name}` is the program's name and `{build}` the
camcraft that posted it), word
formats, units (`units = "inch"` writes `G20` and converts every length and
feed, as `masso-inch` does), line numbers, and whether drilling is posted as
canned cycles (`drill_cycles`, off in
every built-in profile until cycles have been dry-run on the machine), and
whether its control reads a dwell's `P` as whole milliseconds
(`dwell_in_milliseconds`, on in the two Masso profiles; off, seconds). The
three inch profiles write a feed to a hundredth of an inch a minute
(`feed_decimals = 2`). A cutting feed whose `F` word would read nought at a
profile's places (under half of its last place, 0.5 mm/min where it writes
whole millimetres) is refused, saying so: no control moves at `F0`. Golden files
in `crates/camcraft-post/tests/golden/` hold the output.

Each built-in profile says its `revision`, a whole number raised whenever
what it writes for the same path changes; a test holds each to its golden
file. A program's fingerprint takes a built-in post by its name and, above
1, its revision, so a setup posted by a build whose post wrote otherwise
reads as out of date. The three inch profiles are at 5, raised by 0.19.1's
feed words, by the lines saying where the work zero is, by the list of
tools and by the centres of arcs; every other is at 3, raised by those lines
and that list. So a setup posted by a build before any of them reads as out of
date. A profile file needs none: its whole content is fingerprinted.

Every built-in profile's program begins with its name and, on the second line,
the build that posted it: `(camcraft 0.11.1+a1b2c3d)`, the version and the first
seven digits of the commit it was built from, with `.dirty` after them where
the build's tracked files differed from that commit, and the version alone,
`(camcraft 0.11.1)`, for a build made without its repository, as from a source
archive. A build that is not a release build says so in place of the commit,
`(camcraft 0.11.1+dev)`. It is the build a saved job's `written_by` names, and what
`camcraft --version` says. The Centroid profiles' comments hold no `+`, so
theirs reads `(CAMCRAFT 0.11.1 A1B2C3D)`.

Under the header, every program lists its tools
([Tool numbers on each machine](#tool-numbers-on-each-machine)). Then, before the
first operation, it says where its
work zero is, on which work offset, so the operator reads it before cutting
([decision 0101](decisions/0101-the-program-says-its-work-zero.md)):

```text
(Work zero G54: stock, front left corner, bottom)
(Z0 is on the bed, under the stock. Touch off Z on the bed.)
```

The place comes first: a point of the setup's box (`stock` or `models' box`;
a corner such as `front left corner`, the `middle of the front edge`, or the
`centre`; then `top`, `halfway up` or `bottom`), `the model's own zero`, or a
point picked on a model (`a corner of model bracket`, `the centre of a round
edge of model bracket`, `the middle of an edge of model bracket`). A zero
moved by an offset says so after it in the program's unit: `, moved X1.5 Y0
Z-2 mm`. The model's own zero and a picked point say too how far the zero is
from the stock's front left corner: `, X12.5 Y8 mm from the stock's front
left corner`.

The second line says where Z0 is against the stock as it stands in the
setup, in the program's unit to the places its coordinates have, so the
operator can check it with the tool; within the tolerance the job posts at,
the zero is on a face:

- on the bottom: `Z0 is on the bed, under the stock. Touch off Z on the bed.`
- on the top: `Z0 is the top of the stock, 20 mm above the bed. Touch off Z
  on the top of the stock.`
- between: `Z0 is 16.8 mm above the bed and 3.2 mm below the top of the
  stock.`, both figures, so it can be set from either;
- above the top or below the bottom: `Z0 is 2 mm above the top of the stock
  and 22 mm above the bed.`

Where the setup's blocks have tops at other heights, the highest is named,
`the top of the highest stock`; where their bottoms differ, the lowest is,
`the bottom of the lowest stock`, in place of the bed, since not every block
then stands on it.

The stock is measured as it stands when the program starts
([decision 0108](decisions/0108-the-stock-as-it-stands.md)). In a setup
that starts from another, that is what the other left: a block faced on
top and turned over rests on its faced side, so it is as thick as it was
left. A setup posted as one program is zeroed once, before anything is
cut. A setup posted as one program for each operation or each tool is
zeroed before each program, and a program after the first says where Z0 is
against what the programs before it left. Where they lowered the top, the
top is `the top of the stock as it now stands`. Where Z0 is on the top the
setup started with and the programs before cut some or all of it away, the
second line says how to set Z on what is left:

- all of it cut away: `Z0 is 2 mm above the top of the stock as it now
  stands, and 22 mm above the bed. Earlier programs cut away the top that Z0
  was on. Touch off Z on the top of the stock and set Z to -2, or touch off
  on the bed and set Z to -22.`
- some of it: `Z0 is the top of the stock, 22 mm above the bed. Earlier
  programs cut away part of it. Touch off Z on the top of the stock at its
  front left corner, which is still uncut.`: the uncut corner of the stock
  nearest the zero, seen from above, a square 10 mm along each side of it
  that still reaches the top all over. Where no corner is uncut, it says
  `Touch off Z only where the top of the stock is still uncut.`

The setup's CC257 warns of such programs. Across, nothing is measured again:
X and Y are set once, before anything is cut.

A setup set on dowel pins ([Locating a block turned over](#locating-a-block-turned-over))
says no place for X and Y, since the pins set them. Its first line names the
setup that bored the holes, and the lines after it say what to do; the
second of these is there only where that setup was cut on another work
offset, and the last is the Z line above:

```text
(Work zero G55: X and Y as setup top left them, the block on the two pins)
(Set the block on the two pins. Do not touch off X or Y.)
(Copy X and Y from G54 to G55.)
(Z0 is the top of the stock, 20 mm above the bed. Touch off Z on the top of the stock.)
```

The setup that bores the holes adds, after its own lines, `The pin holes go
into the spoilboard. Leave the spoilboard in place until setup bottom is
cut.`

A program holding more than one operation says it again
before one cut at another offset or zero, which no posting makes today (one
program holds one setup). The lines are the profile's own comments, cleaned
as every comment is: the Centroid profiles write them in capitals without the
colon or the apostrophe. A model's name is written without any bracket it
has, `jig (left)` as `jig left`, so nothing in the line reads as the comment
ending.

The Masso profiles number blocks from `N10` in fives, comments not, never past
five digits: after `N99995` the numbering starts again from `N10` (a profile's
`numbering.highest`, the highest number a block may carry; left out, the
numbers run on). The reader takes no
meaning from block numbers. They write
numbers without their trailing zeros but with their point (`Z2.2`, `I0.`, `F150.`), inches to four places.

The Centroid profiles are for CNC12 on an Avid CNC router (the EX control), and
write `.tap` files with no line numbers, no trailing zeros and no bare point (`Z2.2`, `I0`, `F1200`; feeds to a hundredth in
inches), and comments in capitals holding only letters, digits and ` .,=_-`
(`comment_upper`, `comment_chars`). CNC12 runs Avid's tool change at `M6`, which
measures the tool on the tool height setter, and the first move down after it
takes up that length (`length_offset`: `G43 Z25 H3`).

The GRBL profile (`grbl`) is for a router or mill run by GRBL 1.1 or a
control that takes the same words. GRBL has no tool table and no tool
change of its own, so a program begins by stopping for the operator,
`(fit tool 2: 3mm flat)`, `T2`, `M0`, and goes on at cycle start. While a
program is stopped at `M0`, GRBL takes no jog, and nothing in the program
sets the new tool's zero, so a program for it holds one tool: the tool is
fitted and zeroed before the program is started, and the stop only waits for
cycle start
([decision 0111](decisions/0111-one-file-a-tool-where-a-tool-cannot-be-zeroed.md)).
One file for a setup of two tools is refused before anything is written,
saying to write one file for each tool (`files = "per-tool"`) or each
operation, and a machine posting `grbl` put in a job in the app
gets one file for each tool.

**Home a GRBL or CutControl machine before running a program.** Their safe
retract, at the start, between operations and at the end, is `G53 G0 Z0`:
straight to Z0 in machine coordinates, which is the top of Z only once the
machine has homed. On a machine that has not homed, or has no homing
switches, machine Z0 is wherever Z was when the control was switched on or
reset, and the line can drive the tool down into the stock or the bed.

The CutControl profiles (`cutcontrol`, `cutcontrol-inch`) are for the
control a small gantry mill, the MR-1, is sold with: a modified GRBL with no
tool table, which takes no `T` and does nothing at `M6`, so each tool is
fitted and zeroed by hand before its own program is started. **They have not
yet been run on the machine**; each is written from the maker's published
material and a user's 2023 list of the codes that work, and its file says
what is not confirmed. What they do:

- no tool change at all (`tool_change = "none"`): a program says in a
  comment which tool to fit and zero, `(fit tool 3 and zero it before
  starting: 6mm flat)`, and writes no `T`, `M6` or `M0`. A program holding
  more than one tool cannot be written: one file for a setup of two tools is
  refused before anything is written, saying to write one file for each tool
  (`files = "per-tool"`) or each operation, and a machine posting
  `cutcontrol` put in a job in the app gets one file for each tool. Read back, the first operation's
  tool is the one fitted, and a `T` or `M6` in the program is refused;
- the machine must be homed before a program is run (above: its safe
  retract is `G53 G0 Z0`);
- a helix written as straight moves along it, none straying more than
  0.002 mm from it (`helical_arcs = false`), until someone has seen the
  control cut one; level and upright arcs stay arcs, by `I J K`;
- no canned cycles and no length offsets; flood coolant `M8`, off `M9`;
- no `M2` or `M30`, which the control was listed as not taking: the program
  ends with the spindle stopped (`M5`), the tool raised (`G53 G0 Z0`) and the
  coolant off (`M9`, whether or not it was on), and nothing after
  (`ends_at_file_end`). Read back, the end of the file is the program's end,
  and must find the spindle stopped and the coolant off;
- `.nc` files, comments in round brackets, no line numbers, numbers without
  trailing zeros; in inches, feeds to a hundredth.

Before the tool change the spindle
stops and the tool goes straight up clear of everything (`safe_retract`: Masso's
`G28 G91 Z0`, GRBL's, CutControl's and Avid's `G53 G0 Z0`); the first move then goes across
at that height and down to where the path starts, never diagonally from wherever
the change left the tool. A profile without a safe retract rises (or falls) to the path's crossing
height first and goes across there. After the last cut the spindle stops, the tool
goes up again, and the machine goes home across (`end_home`: Masso's `G28 G91 X0
Y0`; Avid's `G0 X0 Y0`, over the work origin; GRBL's
stored `G28` position may be anywhere, so it has none, and nor has
CutControl).

### One program per setup, per operation or per tool

A machine's `files` says how its programs are made into files, each
named after the program's `file`, by default its name:

- `"per-operation"`, what a machine that does not say gets: one program per
  operation that was made, named `<file>-NN-<operation>`, numbered by its place
  in the setup, each as above.
- `"per-setup"`: one program for the whole setup, named `<file>`, holding
  every operation that was made, in order, with the tool changes inside it.
  A machine put in a job in the app says this where its post changes tools by `T<n> M6`. Only such a
  post can write a change of tool inside a program: for GRBL and CutControl,
  whose operator fits and zeroes each tool, one program of a setup of more
  than one tool is refused before anything is written.
- `"per-tool"`: one program for each run of operations, one after another
  in the setup, that cut with one tool, named `<file>-NN-T<tool>`, numbered
  from `01` in the order they are cut: for a machine with no tool changer
  whose operator changes and zeroes each tool between programs. A machine
  posting `grbl` or `cutcontrol` put in a job in the app says this. The
  operations are never put in another order to gather a tool's: five
  operations with tools 1, 1, 2, 3, 1 are four files, `top-01-T1` (the first
  two), `top-02-T2`, `top-03-T3` and `top-04-T1`. Each is whole by itself:
  it begins as every program does (the tool, the work offset, the spindle,
  the coolant, then across at the top and down to the first operation's
  start) and ends as every program does, the spindle and coolant off and the
  tool raised. Within one, its operations follow one another as in one
  program of a setup, below, with the same tool, and a profile with no safe
  retract cannot write a run of more than one.

**A posting removes its own programs it no longer writes.** Once every new
file is in place, each file the job recorded writing for a setup
(`posted_file`) that this posting did not write is removed: after a tool or
an order changed, `top-02-T2.nc` beside the new `top-02-T3.nc`, which could
be run by mistake. A file is removed only where it still holds what the job
recorded writing ([Whose a file is](#whose-a-file-is)). One that holds
something else is left and said so as a warning: it is not the file this job
wrote. Nothing else is looked at, so another job's programs in the same
folder are never removed, however they are named. A removal that fails is a
warning too, never a failure of the posting. What was removed is said: in
the log, and in the command line's `--json` report (`removed`).

A setup posted by 0.24.0 or earlier has no files recorded. Its next posting
removes as every posting did then: each file in the folder that is not one
of this posting's; is named as the program names its files,
`<file>.<ext>` or `<file>-NN-<anything>.<ext>` with its own `file` and its
post's extension, and as no other program of the job in that folder
names its own; and begins as a program camcraft wrote, its first lines
naming it and camcraft in the post's comment style. A file named so that
does not begin so is left and said so. That posting records its files, and
the record decides from then on. Written with `--out`, nothing is removed:
a file that rule would have removed is named in a warning instead.

```toml
[[machine]]
name = "Shop router"
files = "per-setup"

[[machine.program]]
setup = "top"
```

The one program is each operation's own program in order, the header, units,
the work zero's lines, end and footer written once and the block numbers
running on. Between two
operations, after the last one's moves
([decision 0074](decisions/0074-one-program-for-a-setup.md)):

- the coolant off (`M9`), if the last one had it on;
- the next one's comment, `(name - strategy - T<n> G<offset>)`;
- for another tool, what begins every program: the spindle stopped (`M5`),
  the safe retract, the tool change (`T<n> M6` with the tool's comment
  before it; no other post writes one inside a program), the work offset
  (`G54`) and the spindle (`S<rpm> M3`);
- for the same tool, the safe retract, with the spindle left turning; `S<rpm>
  M3` only where the speed differs, and where it turns the other way `M5`
  first; the work offset only where it differs;
- the coolant on, if the next one has it;
- then across at the top and down to the next one's start, as after a tool
  change.

The tool always goes straight up clear of everything between two operations,
even with the same tool: each operation's moves were checked inside it, and
no move from one's end to the next one's start at a lower height was. A
profile with no safe retract cannot post a setup as one program, and says so.
The program is read back as each operation's own is, each operation against
its own path, its own tool, spindle and coolant; between two operations the
tool may not move until it is at the top of its travel, and goes across only
there.

`camcraft post` writes its one operation as one program either way.

A path's arcs are arcs in the program, not strings of short moves: `G2` or `G3`
in the plane they turn in (`G17` level, `G18` or `G19` for an arc in an upright
plane, such as a lead), a helix with the third axis moving, the plane put back to
`G17` before the spindle stops. The engine makes an arc only where a three-axis
machine can cut one, about X, Y or Z; elsewhere, as a lead on a pass running
across the part at an angle, it makes short straight moves within the tolerance,
so the program is always the path that was simulated. With centre offsets
(`arc_style = "ij"`) no block turns more than half a turn, and with a radius
(`"r"`) no more than a quarter, whose sign would otherwise have to say which way
round. An arc shorter than 0.25 mm across, whose ends could round to the same
point and read as a full circle, is written as straight moves within 0.002 mm
of it. Where the centre's words, each rounded by itself, would leave the
arc's two ends more than 0.004 mm unequally far from it, as some in inches
would, the centre is written where they are equal, a few thousandths of a
millimetre along the chord: past that a control may refuse the arc and stop.

A program is checked by what it does, not by what it says.
`camcraft_post::readback` reads one back as a controller would (units, distance
mode, arcs by centre or radius in any plane, helices, drilling cycles, `G28`,
`G53`, length offsets, tool changes), by RS274/NGC, where `G80` leaves no motion
in force, so camcraft's programs run on controllers of either convention (a program
given to `compare` is read by the Fanuc one, where the motion before a cycle
returns after it), refusing anything it does not understand,
and replays it against the path it was posted from: every move reached in
order, no cut made a rapid, feeds as asked, arcs on the same curve turning the
same way. It holds the program to its safety too: never across from a height
it does not know, nor across and down at once; the spindle stopped for the
tool change and before it turns the other way; the right tool, work offset, length offset, spindle and coolant
in force before the first cut; after the last cut only up, and across only
once clear. The tests read back every built-in profile, set every way it can
be, in both units, over the golden fixture, hundreds of arcs and drilled
holes, and the real paths of the example job and the lego contour; and
programs broken on purpose, one fault each, to show each fault is caught. To
read back a job of your own, every setup for every built-in post:

```sh
CAMCRAFT_READBACK_JOB=path/to/job.camcraft cargo test -p camcraft-session --lib readback_job -- --ignored
```
