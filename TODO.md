## todo list by dan for claude

Where a note below says "local main" or names a branch (`cut-analysis`,
`adaptive-steering`), that work is on `main` now: every decision it names
went out in a release by 0.15.0, and the history was begun again on
2026-12-01 as one commit, so commits named before that date name nothing.

## State, 2026-12-30, at release 0.29.0

CHANGELOG.md has what went in since 0.28.0 in full: a job's machines hold its
programs, each posted by itself, and there are no System machines
([decision 0136](docs/decisions/0136-machines-and-their-programs.md)).
Next: the untested operations are gone over one at a time with the owner.
For the owner to decide:

- Whether a new pocket or 2D adaptive should start on what is picked, not on
  the models' outline: with the outline, a floor picked is not what is cleared.
- Whether the full run should also run the 185 tests of `camcraft-gui` and
  `camcraft-ui` that need the feature `ui-snapshots`, which no gate runs:
  about 4 s, and a build.

## State, 2026-12-16, before release 0.25.0

What went in since 0.24.0; CHANGELOG.md has each in full. Some programs
moved, each said in its commit: the later programs of a setup that starts
from another (decision 0108), GRBL posting one file a tool (decision 0111),
and the three fixes held by `fixtures/jobs/notch-and-holes.camcraft`.

- **The stock as it stands**
  ([decision 0108](docs/decisions/0108-the-stock-as-it-stands.md)): a setup
  that starts from another is laid out on what that one left, and CC257.
  Clearance under the stock's top, a slot as wide as the tool, and holes
  under stock ([decision 0109](docs/decisions/0109-where-nothing-is-known-over-the-stock.md)).
  CC258 and CC259
  ([decision 0110](docs/decisions/0110-stock-in-openings-and-tabs-that-hold.md)).
- **One file a tool on GRBL and CutControl**
  ([decision 0111](docs/decisions/0111-one-file-a-tool-where-a-tool-cannot-be-zeroed.md)),
  and **a job knows the files it wrote**
  ([decision 0112](docs/decisions/0112-a-job-knows-the-files-it-wrote.md)).
- **Starting values by the job's unit**
  ([decision 0113](docs/decisions/0113-round-inch-starts.md)); a new
  stock's 25 mm margin and a new fixed box on the models' bottom.
- **A model in a layout more than once, and repeated in a row or a grid**
  ([decision 0114](docs/decisions/0114-a-model-in-a-layout-more-than-once.md)).
- **Several rows selected in the tree and the Delete key**
  ([decision 0116](docs/decisions/0116-several-rows-selected.md)); *Delete*
  where a thing goes from the job, *Remove* where it stays elsewhere.
- **A model's own origin**, Face up and Face down on the model, a model
  following its numbers at once, the selected model outlined
  ([decision 0117](docs/decisions/0117-a-models-origin.md)).
- **Checks said plainly**: every check and warning in whole sentences, in
  the job's unit; the Checks window, the tree's marks and the dock counting
  the same findings. A fixture from a model file.
- Left for the owner: the four points under *For the owner* in decision
  0113 (a metal's inch tolerance, a thread's inch pitch, the 0.5 in gaps,
  and a change of unit moving nothing). Not done, in their records:
  0114's pick naming one copy and patterns at an angle, and 0116's
  dragging several rows. There is no decision 0115.

The items of the state before 0.24.0, below, are still open.

## State, 2026-12-15, before release 0.24.0

What is in hand and left. CHANGELOG.md has what went in since 0.23.0.

- **Cut by the grain**, stage 5 of
  [decision 0097](docs/decisions/0097-cut-by-the-grain.md), behind the same
  switch: the last pass of a hole eased against the grain, and a note on
  roughing, whose own exit at weak corners is not addressed.
- **Parallel's rings round the walls** are to be cut from the top down
  ([decision 0014](docs/decisions/0014-walls-for-every-finish-over-the-part.md)).
  A ring at a wall's foot is cut before the one at its top. A shank check
  catches it.
- **Needless lifts**: Analyze calls the hops a parallel finish cut both ways
  makes by the grain needless (CC243). Each hop takes the tool over stock to
  a stretch cut backwards, as decision 0107 asks.
- **A model laid in a layout**: its panel shows no measures. The model's own
  panel does.
- **What the view, the panel and the dock show**: the two leftovers item 19
  of PROGRESS.md names, for the owner to say. They are selecting by a click
  in the view, and the checks in the dock beside the analysis.

## State, 2026-12-10, before release 0.23.0

What went in since 0.22.0, none of it listed below before; CHANGELOG.md has
each in full. No program moved.

- **The shared folder**
  ([decision 0092](docs/decisions/0092-the-shared-folder.md)): one setting
  for the tool and machine libraries, the themes and the preferences that
  are the same on every computer, in place of Settings' *Tool library*.
- **What is shown**
  ([decision 0093](docs/decisions/0093-what-is-shown.md)), all five
  stages: one way to select and the view's caption; one Simulate switch in
  place of each setup's Setup, Playback and Analyze; the dock across the
  window with the transport, *At the playhead* and the analysis; the view's
  Display panel in place of the Show box; generating as bars in the dock
  and on the tree's rows. Left for the owner to say: selecting by a click
  in the view, and the checks in the dock.
- **The tree**: a Job row with the unit, a + on each row that adds, the
  menu bar File and Edit, Tools, Machines and Settings as buttons, the NC
  programs group, the setup shown in bold and a mark on the operation the
  playhead is in; a layout's Stocks and Models groups, dragging rows, and
  *model* for a model laid in a layout
  ([decision 0094](docs/decisions/0094-tree-groups-and-drag-and-drop.md)).
  The machine library's Motion tab laid out as its Spindle tab.
- **The start screen**: each recent job's folder, and a job that cannot be
  opened said once, in plain words.
- Left over: the sheet's line in the log (`5 of 5 part(s) placed`, which
  two tests read) still says *part* for a model laid in a layout; and the
  README's pictures show the window before the tree's work.

## State, 2026-12-10, before release 0.22.0

What went in since 0.19.0 (releases 0.20.0 and 0.21.0, and layouts for
0.22.0), none of it listed below before; CHANGELOG.md has each in full:

- **0.20.0**: a machine numbers the job's tools as its changer keeps them
  (decision 0075, amended); a V-bit or chamfer mill keeps clear of faces
  avoided ([decision 0087](docs/decisions/0087-one-tool-described-once.md),
  stage 1); each operation setting described once
  ([decision 0085](docs/decisions/0085-an-operation-resolved.md)); a run
  kept by what each stage is made from
  ([decision 0086](docs/decisions/0086-a-run-is-kept-by-what-each-stage-is-made-from.md)).
- **0.21.0**: one field for every input, what is typed taken on Enter, Tab
  or leaving ([decision 0088](docs/decisions/0088-what-is-typed-is-taken-first.md),
  [decision 0089](docs/decisions/0089-one-field-for-every-input.md)); a
  job shown in its own unit; a model may be one body of its file, and Face
  up… and Face down…
  ([decision 0090](docs/decisions/0090-a-model-may-be-one-body-of-its-file.md)).
- **Layouts** ([decision 0091](docs/decisions/0091-layouts.md)), all five
  stages, for 0.22.0: job format 4; a setup holds layouts at places on the
  bed; blocks apart cut one after another; two new held jobs. Left: the
  record's *Not done*.

## State, 2026-12-07, at release 0.19.0

What went in since 0.17.0 (releases 0.18.0 and 0.19.0, the same day), none
of it listed below before:

- **Metals** ([decision 0083](docs/decisions/0083-metals.md)), asked for on
  2026-12-07 for someone cutting steel on a small gantry mill. Built: a
  stock can be steel, aluminium or brass (stage 1); a machine says what its
  spindle does, with CC118, CC119 and CC250 (stage 2); power, torque and
  tool bend in a metal, with CC251 to CC253 (stage 3); paths and defaults
  for metal, CC120, CC254 and finishing passes on contour and 2D profile
  (stage 5); one file a tool and the `cutcontrol` post (stage 6). Built
  for 0.19.0: stage 4, speeds and feeds worked out from the material, a
  tool's coating, metal tools in the System library; and stage 7, holes: a
  drill's preset by the revolution, pecks by depth, holes drilled through,
  spotting and eight spot drills, a dwell posted as a pause. Not started:
  a held steel job (8).
  - Waiting on Dan: the tool-bend limit (0.025 mm leaving stock, the job's
    tolerance cutting to the part; camcraft's own figure, none is
    published); the choices each stage's "as built" lists.
  - Waiting on someone with the mill: the `cutcontrol` post has not been run
    on its machine; decision 0083, stage 6, lists what to ask. Nothing
    camcraft writes has cut metal.
  - A steel part needs drilling, 2D profile, 2D pocket, bore, thread and
    chamfer, none reviewed yet, all offered as untested.
  - For Dan to decide: the command
    line's exit status `2` follows the run's warnings (an operation's or a
    model's), not a check's finding at warning level, so a job whose only
    findings are warnings ends `0`: should a warning finding end `2`? A
    usage error also ends `2`, the status `2` has for "warnings, programs
    written": keep it (a script may read it), or give usage errors their
    own?
- **Every operation is offered** ([decision 0084](docs/decisions/0084-untested-operations.md)):
  those not in `REVIEWED` under an Untested group and tagged untested; the
  setting that hid them is gone.
- **The post is the machine's** ([decision 0081](docs/decisions/0081-the-post-is-the-machines.md)):
  job format 3.
- **Results as JSON and `camcraft picture`**
  ([decision 0082](docs/decisions/0082-results-as-data-and-pictures-without-a-window.md)).
- **Fixtures on the setup** ([decision 0080](docs/decisions/0080-fixtures.md)), every stage.
- **A machine is made in the machine library**: the NC program panel's *Add
  to machine library* became *Open machine library* (decision 0077, amended).

## Found 2026-12-01 to 2026-12-03, not yet planned

The one thing decision 0075 (NC programs) left unsolved that is still so.

- **An NC program's folder that differs between computers.** The folder is
  saved in the job file, relative to it or absolute. Two computers sharing a
  job whose folders differ need one relative to the job; nothing helps where
  that cannot be.

## Found 2026-12-18 with the move to SolidCraft's kernel, for later

Left as they are for now (Dan, 2026-12-18); decision 0118 has the measurements.

- **A dome's crown with no level.** Roughing finds a crown only where the
  mesh has a level triangle there (decision 0044's open point). On
  `fixtures/jobs/passes.camcraft` pocket clearing now leaves 1.5 mm over the
  dome. Find crowns from the true highest places instead.
- **A cone to a point in many triangles.** `camcraft_import::ruled` cannot
  lay a cone again past its tip, so `cone_point.step` has 4,218 triangles
  where ogeom gave 255.
- **A comparison that differs from itself.** `camcraft compare` of
  `examples/sheet.camcraft`'s cut-out with its own posted program finds 0.6 %
  of the columns lower in the other, up to the whole 20 mm, and 1,700 mm³
  more stock removed, most of it between the parts. The two should be alike:
  find what the comparison cuts differently (found 2026-12-25).
- **The kernel's build time.** Building it adds about 28 minutes to a clean
  debug build of the app.
- **Ramp steps down at a lap's start.** A lap can start up to 0.025 mm lower
  than the last one ended, a short steep step, as on `ops_3d`'s ramp
  regression tests near X-20.2 Y-9.3. Safe, but not smooth; main has it too.

## Found 2026-12-21 with the 3D Spiral's coarser sampling, for later

- **The laid spiral turns back where the floor the ball reaches is very
  narrow.** On `fixtures/jobs/two-layouts.camcraft` the finish's 4 mm ball
  runs over the plate's 4 mm slot, where it reaches the slot's floor only
  on a line down the slot's middle and in a small area at its corner (about
  X11 to X13, Y2 to Y4 in the program). The spiral as drawn crosses the
  corner smoothly; laid on the exact surface, the path runs out sideways,
  as far as the next turn's line, and doubles straight back, and some
  passes dive to the floor at one point and climb straight out. Laying is
  the same code on main and on the branch, and both do it: in the window
  X10.9 to X13.4, Y1.5 to Y3.6, main's program turns back by more than
  120° in 7 places, after legs of 0.20 to 1.52 mm, and the branch's in 3,
  after legs of 0.35 to 1.53 mm. How many passes reach the floor there,
  and so how often the passes are broken (CC204, CC230), depends on
  where the turns happen to cross the corner: at stepovers of 0.79,
  0.795, 0.8, 0.805 and 0.81 main broke its passes 10, 6, 5, 12 and 13
  times. At the tip of the plate's V-shaped pocket (X-3.8 Y-19.9) the same
  thing leaves three cut points of a pass 0.07 to 0.22 mm above the floor
  before a break. The laid line can also drop straight down there: the
  branch's program goes from Z8.27 to Z7.42, 0.85 mm, at the one point
  X-3.92 Y-19.72, where main's slopes down 0.62 mm over 0.09 mm. Safe (nothing is cut too deep), but not as it should be:
  laying should follow the drawn line across a floor narrower than its own
  steps, not wander off it.
- **How many rounds a 3D Spiral keeps can turn on a rounding.** The spiral is
  drawn again with closer turns while that brings the widest gap down, and
  the first round that does not ends it. A trial that moved where a level
  move of the tool enters the part by a billionth of a millimetre changed
  which round that was: on two-layouts' finish 5 rounds were kept where it
  is 3 today, and the widest gap was 1.216 mm where it is 1.472, at a
  0.8 mm stepover. The dish's spiral moved too, not yet shown to be for the
  same reason. The same job still gives the same program every time; but a
  small change to the program or the part can change the turns, and today's
  choice is not always the better one. No fix is chosen.

## Found 2026-12-23 with adaptive clearing on the exact stock, for later

Decision 0129 has the design.

- **Adaptive: a small way judged by all the tool does.** A small way is
  judged as the whole of what the tool does to reach and take the piece, the
  leg and the way together, on the stock as it stands, from its first bite to
  its last, held to the limit throughout, by the same `bites` a pass is
  judged by. Three cases show it: a strip on `ops_3d` at Z15.5 (X29.7
  Y-20.4), weighed after being shrunk; a piece on the busy level at Z6
  (X72.9 Y58.9), which the leg to it takes and the way along it does not; and
  a crumb 0.15 mm square in open ground, to which no way down is found.
- Adaptive: a small piece of stock left between passes is sometimes not
  taken though it could be: it is weighed after being shrunk, or by the way
  along it and not the way to it, or no way down to it is found in open
  ground. (The item above is its mend.) Three such pieces are left at the
  hole's rim by the pass round the band in
  `a_carried_adaptive_clears_only_what_stands`, where one pass took it all
  before, and three small passes come back for them (drawn in the trial's
  `b2/band.png`, and as it was in `b2/band-main.png`).
- Adaptive, with feed from the cut on: a way across that passes close round
  stock is fed as a cut, not at the fastest feed, when smoothing is on and
  stay-down clearance is 0. (0 is what a job file that leaves it out has; a
  new operation in the app has 2 mm.)
- Adaptive: at a sharp corner a pass can turn away from the stock and go
  round in a circle, where straight on would have taken more; a mend is
  written and tested, but held back.
- Adaptive: where a pass starts, it can run about half a millimetre along the
  wall before it goes into the stock.
- Adaptive: a way from one pass to the next that has to go round posts can be
  longer than it needs to be.
- Adaptive: whether a way to the next pass stays down goes by its length, not
  by which is quicker. On a small pocket open on two sides seven ways of 23 mm
  are fed, and the pocket takes 24.1 s where lifting took 21.6.
- Adaptive: among many posts the passes change lane more often than they did,
  and such a level takes about 4 % longer to cut.
- **Adaptive: one width for "in air" and "takes nothing".** A pass asks the two
  by different widths (decision 0129, point 12), so over a film between them it
  goes on for more than a tool radius before it ends. It was tried with one:
  a pass ends after a radius of moves that each take under a sliver's width.
  The ends over a film were gone, but six posted files of the eleven jobs
  moved (the bowl, the dish, the light pocket, the narrow channel, ops-3d and
  the pocket at a 0.6 mm load), the busy level lifted 4 times where it lifts 3 now
  and 2 before the exact stock, and the time was 0.999 of what it is.
- Adaptive: the pocket at a 0.6 mm load had one move fed 15.5 % slower than in the
  build before it (F1245.2 to F1052.2, 0.016 mm from X-11.995 Y6.979 to
  Y6.995, at Z5 and at Z4), seen on an early build of the exact stock. The move
  is a side of a triangle 0.058 mm round that ends where it began. Look whether
  it is still there and, if so, whether the slower feed is right.
- **CC248: a crumb or a strip.** What is left is told where it is wider than
  the job's tolerance, however little of it there is. The full-width pocket is
  told of a post at X-8.939 Y3.918 that stands through Z5 and Z4: 0.017 mm² in
  area, 0.18 by 0.17 mm, 0.11 mm at its widest, and 0.1 mm³ in all. To tell a
  crumb like that from a strip as wide, the rule would have to ask how long a
  piece is too, by its area over its width, 0.15 mm for the post, or how much
  it holds. Decide which, and from what size it is worth telling.
- **The air test on finer points.** `no_move_fed_as_air_comes_near_the_stock`
  reads the stock at points 0.01 mm apart. A copy that reads 0.001 mm apart
  near the tool passed (decision 0129, point 8); it could take the test's
  place.

## Found 2026-12-19 with tabs on the layout, for later

Decision 0120 has the design.

- **Formulas in a layout's tabs.** Tab width, height and spacing were
  an operation's settings and took formulas; a layout has no formulas of
  its own yet, so they take plain numbers.
- **Tabs placed by hand**, beside the evenly spaced ones.
- **A margin round a tab for the finish.** The clearings cut right up to a
  tab; a finish then rides over it, so nothing is left on its sides.

## Found 2027-01-02 in the night's audit, for the owner or for later

- **Dowel pins.** CC265 warns of a cut over a pin. Should operations, links and
  CC117 keep clear of pins? A job would have to say how high each stands.
- **Fractions in a field.** Should `3/4in` and `1 1/4in` be read as inches? The
  first is refused since decision 0143, as it divides by four inches.
- **A job file another computer changed** after it was opened is saved over with no
  question.
- **Bore and Circular on a rounded corner** go the whole circle round. On an outside
  corner the checks refuse that.
- **2D Chamfer beside a face that is not upright** digs into that face by up to
  0.45 mm. The checks refuse it. What keeps it off leaves out the faces the edge
  joins.
- **Trace with a negative axial offset** along the part's own edge always fails its
  checks.
- **A hole slightly wider than the tool** (6.1 to 6.6 mm for 6 mm) is left full by
  Pocket Clearing, with only the note CC206.
- **A model's file added again** with Add models leaves the older model on its old
  shape.
- **The Log** shows the tab in front, so a failure in another tab's job opens a log
  without it.
- **A wall lower than the tool's radius** is not steep ground, so Parallel can leave
  a strip at its foot (see item 9 under *The engine's core questions*).
- **Pocket clearing with stock to leave can pass by a wall** that has a little more
  on it than asked: with 0.5 mm to leave and 0.65 standing it went beside two walls
  of four, by where the wall falls on the stock's grid (`standing` in
  `pocket_clearing.rs`).
- **A helix or a ramp can take the holder into the stock** in an operation set to
  trim for it, as only passes and links are asked. CC108 fails the job. Judging it by
  the whole clearance also drops leads that touch nothing, so it wants real contact.
- **No check fails an end mill fed straight down through deep stock** (CC105 reads
  cuts and links). One would have found Bore's plunge.
- **Trace, Chamfer and Engrave** go straight down through stock nothing has faced.
- **Project and Trace with a negative axial offset** always fail CC107 and CC112,
  though the job guide says they run below the surface.
- **Scallop in a channel two tenths wider than the tool** leaves rings up to 1.5 mm
  apart: the field's lines come in bits of one segment along one wall.
- **Grain finish with a flat mill** fails CC112 by a hair at a part's outside corner.
- **Leads pass a boundary** the tool is to stay inside, by the lead's radius.
- **A picked pocket's edge loop too narrow for the tool** is left with nothing said; a
  picked floor is now named (CC207).

## Foundational changes

From an audit of the whole code on 2026-11-21, asked for after Scallop's
heightmap turned out to be the cause behind two days of patches. Each item is
a choice of representation or structure that caps how good results can get, or
that makes special cases pile up round it. They are not bugs or missing
features. The rule: fix these at the root, in this order, before building more
on top of them.

Each says what is there today, what it costs, the change, and how sure the
audit is. "Read" means the claim was checked in the code; "to confirm" means it
is reasoned from the code and wants a test or a measurement first.

### In progress

1. **A view of the part along the surface, in place of the heightmap lattice.**
   - Today: Scallop, Pencil and the steep-ground split for Parallel, Spiral,
     Radial and Morphed Spiral all work on a lattice seen from above, one
     height a node (`strategy/field.rs`, `camcraft_geom::trigrid`, `cut`).
     Nodes are even seen from above, not along the surface.
   - Costs: steep and upright ground is badly resolved; bumps near where the
     tool leaves the part; five patches in Scallop; Pencil has the same flaw
     with none of the patches and leaves upright stretches out.
   - Change: a triangle mesh of tool positions, edges about a pitch long along
     the surface, in `camcraft_geom`. Plan: decision 0042 and
     `surface-mesh-for-scallop.md`. Stages A to D.
   - Sure: high (read, and measured on a user's bowl).
   - State, 2026-11-23: done for Scallop (decision 0050, local main). Stage C
     as first planned (points added down walls by drops, joined by rules of
     its own) failed on real programs twice and was dropped. What replaced
     it: one surface of where the tool's tip can be, walls and the flank
     beside the part as faces, cut at the Bottom; drops at lattice nodes,
     exact level moves along lattice edges on steep ground, a foot at the
     foot of each upright wall; cells joined by a fixed table and cut into
     their best-shaped triangles; each ring point laid by the measurement
     that suits its slope. On a user's bowl the outside rings went from
     about 2,000 height reversals over 0.02 mm to 16 to 34, with no lifts
     and 4 to 5% less fed; passes broken at a wall on the test part went
     from 9 and 4 to none. Five patches and the separate level rings are
     gone.
   - Left, in the decision's own list: the surface takes about 20 s to build
     on the bowl where the grid took 4 (run time up 11 to 39%); small steps
     in the first ring under a rim, from the facets of the band's edge; a
     tiny loop where one vertex sits on a ridge of the field; rings bunching
     at the Bottom when cut inside out under a tilted leaving line; the step
     from the flank onto the part still lifts on one test part; slots the
     tool barely fits; three or more feet meeting in one cell not looked at.
   - Next on the same surface: Pencil (its lines are the surface's creases),
     and the steep-ground split under Parallel and the patterns (item 9).
   - To ask Dan: one field for both cut orders (inside out cutting the same
     rings in reverse) would remove the blend and close every ring, but
     changes what inside out does on his bowl.

   - 2026-11-24: Dan looked at Scallop's toolpath on his bowl and listed what
     it gets wrong for him: rings on the floor linked one to the next round a
     centre line, blank bands either side of the rim, three ring families
     that do not blend across the shape. Those are what Scallop is, lines a
     constant distance from an edge, and they are older than the new surface.
     What he wanted became an operation of its own, **3D Spiral** (decision
     0051, local main): one continuous spiral whose turns follow the bottom
     edge and the rim's two edges and change gradually between, the stepover
     a maximum. On his bowl: one pass, 44.6 m against Scallop's 39.5 m, a
     model of his controller predicts it faster (5.5 against 6.1 minutes).
   - To do for 3D Spiral: a timed air cut on Dan's machine of the same path
     as straight moves and as arcs, since the model cannot say which runs
     faster; a pocket of two deep places joined by a narrow channel is cut in
     pieces where it should be refused; sharp edges that are not a rim flat
     are crossed with a corner; faces to machine or avoid; the height along
     the path rises and falls by a few hundredths on the floor (facets, or
     the part: not established).
   - The same part on a sheet is sampled from the corner of the whole
     sheet's area, so two copies of it can be cut with a turn's difference
     (found 2026-12-22). The made-up dish at a 0.8 mm stepover, its lattice
     moved to 16 places a quarter of a cell apart, is cut in 52 turns at 11
     of them and 51 at 5, each within a hundredth of its stepover; before
     the count was fitted both ways it was the same at all 16. Sampling each
     piece of ground from its own corner, its squares too, would make the
     copies alike; the pieces would have to be known before the sampling
     ([0128](docs/decisions/0128-the-tools-surface-sampled-as-coarsely-as-it-allows.md)).
   - 3D spiral, 2026-11-25, three faults found on Dan's jobs and mended at
     their causes (local main). CC231 on his job was rounding in the line
     drawn before smoothing, a millionth of a millimetre; the check reads the
     path as laid now. On a second computer the same operation was refused
     for false peaks: vertices of the surface a tenth of a micron from a
     lattice node left slivers the blend read differently by rounding; such a
     vertex is the node now. With the boundary on the part's outline the last
     turns followed the lattice's steps (961 sharp turns); the ground ends on
     the boundary's own line now. The second computer ran the mended build the same
     day: one pass, no warning, every check passed. Left: level vertices up a hollow narrower than the surface
     resolves, near each other and near no node, are still merged only within
     rounding (decision 0050); a made-up bowl twice the dish's size gets a
     shank contact on one move (CC108, 1.66 mm) since the change though its
     path moved under 0.03 mm, thought to be clearance that was already at
     its limit on an 87° wall and not shown to be.
   - 3D spiral's time, measured 2026-11-25: on the made-up bowl the blend's
     solve is the largest phase (about 4.3 s of 9 summed over its bands),
     then sampling the surface (3.2 s) and the first solve (3.7 s). The
     solve's triangular steps run in order, so making them parallel with the
     same bits needs level scheduling: not tried.
   - Clean-up, 2026-11-24: an audit of the week's code ranked 18 things
     (`.claude/reports/Clean-up audit 2026-11-24.md`, not in the repository)
     and the first batch is in: work the 3D spiral did and threw away, bounds
     counted and never reported (CC232 to CC235), code nothing read, missing
     facts that were put down as "machined", helpers written twice, names
     left from the trials, CC229 split from CC231 and both saying where. The
     second batch, 2026-11-25: the surface's build split into its phases, a
     stated reason for every constant of the spiral and the surface (none
     changed), the bowl tests sharing their runs. The third batch,
     2026-11-25, the code of the 3D spiral and adaptive clearing with no
     program moved: adaptive's passes, starts and entries as types, what was
     written twice written once, its long functions split along their own
     comments, what only a module uses private, every unnamed number named
     with its recorded reason or as set by trial, and the spiral's refusals
     for what cannot happen made faults; 66 programs from 39 jobs, most
     with an adaptive option changed, posted the same byte for byte before
     and after each step. Left: the prisms built on
     one thread, and the audit's lower items. A
     quicker search for the spiral's turns was tried and gained nothing in
     six timed runs each way, so it came back out: time the blend's solve
     apart from the turns before trying again.
   - Clean-up of the app, 2026-11-25: its longest panels and frame split along
     their own comments, controls and rules written more than once said once
     (one undo history for a job and the tool library), the UI snapshots the
     same as before; left are the viewport's drawing, the transport bar, the
     live stock's run and the tool editor's holder and presets.
   - Adaptive clearing, under review since 2026-11-24. On Dan's bowl the
     program is 10 minutes at its feed and a model of his machine (500 mm/s²)
     says 31, 24 of them in the closed channel round the outside, which is
     cut in loops 2 to 5 mm across that no machine of that acceleration can
     go round at the feed; posted as arcs it is 43,000 moves for 109,000 and
     no quicker. Research (`.claude/reports/Roughing channels on slow
     machines.md`) puts a ramped slot down the channel's middle and passes
     along its walls at 3 to 5 times quicker there. Built 2026-11-25 as slot
     clearing's new meaning (decision 0052, local main), off to start, a
     switch for Dan to try on scrap: his bowl's roughing 28.1 to 11.1 minutes
     by the simulator fitted to his machine, the channel 24.0 to 4.4. Left:
     the pocket is no quicker (a spiral that takes the pocket's shape),
     lead-ins on the fine levels' rings that are arcs and not hooks, the hook
     where a ring pass ends, quicker moves between cuts. On branch
     `adaptive-steering` (decision 0062): a strip a slot leaves in a channel
     barely wider than the bit is taken in a pass, not dozens of 2 mm ones
     (a step longer than the room beside it found no way on); only the slotted
     job's roughing moves. Left for their own work: ramps that start high,
     rapids between levels and where a slot starts. Decision 0063, chosen by
     Dan 2026-11-27 over the cautious alternative (never above the ramp
     feed): a slot fed by its slope (the cutting feed, going down no faster
     than the plunge feed) and down through the air at the ramp angle; on a
     user's bowl the roughing's time at its feeds about halves. Still to ask
     him: whether helixes and other ramps should follow the same rule.
   - The toolpath load model, approved by Dan 2026-11-25 (plan and research
     in `.claude/reports/Toolpath load model.md`, not in the repository):
     what is good or bad in a toolpath said from the chip the tool takes at
     the speed the machine really reaches. Stage 1 is in (decision 0053,
     local main): a machine's motion in the job, a planner, run times within
     2% of the simulator fitted to his machine. Stage 2a is in (decision
     0054): a run asked to (`camcraft job --chips`) reads the chip each tooth
     takes on every move and says the share of time below, inside and above
     the bit's window, with CC238 (rubbing, clearing operations only) and
     CC239 (a full-width cut deeper than half the bit). On a user's bowl the
     roughing spends over 99.8% of its time in material below the window: at
     full feed its chip is 0.127 mm against 0.150, and the machine averages
     46% of the feed asked. Left of 2a: reading costs 11% to 54% of a run, so
     it is asked for and not always on (it wants reading inside the sweep's
     own loop); the slot rule assumes a downcut bit, since a tool does not say
     which way it lifts chips. Cleaned up 2026-11-25: a run plans each
     operation and works out its chips once, where it planned four times and
     worked them out twice, with no program, figure or line moved. Stage 2b's first half is in
     (decision 0061): a stock says what it is made of, its kind, its wood by
     species or density and its grain; the chips are held to that kind's
     window, hardwood's where it does not say; CC240 notes walls kept by an
     operation cut conventional against the grain; and a material changed
     in the app reads the run again keeping every path. Left of 2b: power
     and force from the density, which decision 0083 found no figure for
     that a person could act on (wood has no power; the unused wood figure
     was taken out 2026-12-07). Cut analysis in the app, asked for 2026-11-26 ("analyze", always
     on, never failing a job): stage 1 is in on branch `cut-analysis`
     (decision 0056): every app run reads the chips; each move keeps what the
     tool did on it, and the simulator says what each move took; a block at
     the foot of the view says it of the move under the playhead; the path is
     coloured by chip, speed reached or depth of cut, with a legend; and what
     the checks found at a move is marked on the path, a click going there.
     It makes the app's generating 28% to 74% longer on the kept jobs (since a cell the side reads counts only where the tool goes on to cut it);
     reading within the sweep's own loop is what would cut that. A depth is
     past a line, and a chip out of its window, only by more than the reading
     can tell. Stage 2 is in on the same branch (decision 0057): the
     *Analyze* tab beside Playback, figures, graphs on one time axis, the
     time by chip thickness and the flags, for the operations chosen; and
     stage 3, whether each path makes sense, eight measures, CC241 to CC246
     as notes (decision 0058); and stage 4, two cuts side by side, a reading
     kept against now or two operations (decision 0059). Not yet: what a
     roughing leaves against the part, and a user's bowl before and after
     the helix fix, which needs both branches merged. To ask him: his
     3/8 inch upcut's flute count, each axis's travel, his controller's
     settings, photographs of any burn marks when he cuts the bowl.
   - Pocket clearing leaves moves under a micron long (10,913 in the rail
     jig's roughing): its offset rings follow the outline in sideways steps
     the post writes as micron steps about half the time. Taking them out
     moves its programs and its distance from the part, so it is for pocket
     clearing's own review, not done with the planner that found them.
   - State, 2026-12-03, of the order of work below: 0.12.0 was released
     with only reviewed operations offered, and releases followed to 0.15.0.
     Reviewed and offered now: adaptive clearing, the 3D spiral, the grain
     finish, facing and, from 2026-12-05, contour
     (`camcraft_job::REVIEWED`). 3D adaptive is under
     review as decisions 0066, 0069, 0070, 0072 and 0073 (PROGRESS.md, What is
     next, item 1). Drilling no longer shows *Largest drop while cutting*: it
     has none, and a job that sets one cuts with the default. The test carve
     happened: the owner has cut wood with camcraft's programs on his router
     since 2026-12-01, and the first cut came out as intended.
   - State, 2026-12-07: releases have followed to 0.18.0.
   - To do for Scallop, when Dan asks: he thinks it was at a good point a
     while ago and found it "very broken" on 2026-11-24. Its programs for his
     bowl from 0.10.0, 0.11.0 and 0.11.1 are posted and rendered (0.9.0
     refuses the job's newer settings); put them side by side with today's
     and let him say which was right, then revert to it or fix forward.
   - State, 2026-12-03: the scallop surface (decision 0050) and the 3D
     spiral (0051) are on main; the 3D spiral now cuts a spiral for each
     separate piece of ground, so copies of a part on a sheet are finished
     rather than refused (0051, 2026-12-02). Cut analysis's four stages
     (0056 to 0059) and the steps longer than the room (0062) are on main.
     The chips are read on every run in the app; the command line still asks
     (`--chips`). Load model stage 2b's first half is in (0061); power and
     force are not. Not established: whether the bowl was measured before and
     after the helix fix.
   - State, 2026-12-07: power, torque and tool bend are worked out in a
     metal (decision 0083, stage 3; CC251 to CC253). Wood still has none:
     its one figure is too loose to act on.
   - 2026-11-24, Dan's order of work from here: only operations he has gone
     over are offered (adaptive clearing and the 3D spiral; the list is
     `camcraft_job::REVIEWED`), the rest behind a setting until each
     has been reviewed; release that as 0.12.0; then 3D adaptive: test it on
     his bowl with pictures, research it, write a plan, and build a new
     operation beside it if that is better than mending it; then a clean-up
     pass over what went in fast (an audit and a ranked list first, then the
     fixes with every held program unchanged). He will do a test carve on
     his machine soon. Drilling shows *Largest drop while cutting* though it
     does nothing there: take it off that tab in the clean-up. (Both since
     done: see the state of 2026-12-03 above.)

### Next: safety and the things everything else rests on

2. **A gouge check that does not depend on the stock grid.** DONE (decision
   0045, released in 0.11.1); one point open, below.
   - Today: the only gouge check on cutting moves (CC107) compares the
     simulated stock with the part, and its allowance is tolerance + smoothing
     + the grid's cell size (`run/mod.rs:185`, `run/pitch.rs`). On a full sheet
     the cell is about 0.3 mm against a tolerance of 0.01 to 0.05.
   - Costs: the verdict gets coarser as the stock gets larger. By the audit's
     reading a wall, rib or pin narrower than about twice the allowance can be
     cut away with the check still passing, and a column within the allowance
     of the part's outline can never count as a gouge.
   - First: a test that cuts a thin wall away and shows whether CC107 passes.
   - Change: drop the tool, with its stock to leave, onto the part along every
     cutting move, as the rapid check (CC102) and the avoided-face check
     (CC111) already do. Cuts into the part on purpose (chamfer, thread,
     engrave) are declared, not inferred. The grid stays for material only.
   - Sure: the dependence on the grid is read; the vanishing wall is to confirm.
   - State, 2026-11-22 (decision 0045, on a branch, not on main): confirmed.
     Tests cut a thin rib, a thin pin, the part's outer wall and a shallow
     groove away with CC107 passing. The new check, CC112, drops the cutter
     shrunk by the tolerance along every feed move and catches each. It also
     found that programs already shipping go a few microns past the tolerance:
     Parallel's passes (0.0043 mm past 0.05 on the rail-jig example) and the
     linker's links that stay down over the part. Cause: a span of a line
     laid on the part is accepted from its ends and middle alone. Fix under
     way: the makers ask the check's own question of each move. CC112 lands
     with that fix. Built once by sampled drops, it was right (one move added
     a job) but 30 to 60% slower on fine finishes. Rebuilt exact: over one
     triangle the drop of a convex tool is a concave function of where the
     tool is, so how far a straight move goes into the part is found triangle
     by triangle with a certain bound, no sampling. DONE, released in 0.11.1:
     CC112 and the makers' fix together cost 1 to 9% on a finish, one program
     of the four golden jobs moved (the rail-jig finish, its 127 overruns
     split), nothing is left undecided. Still open after it: the faces a declared cut (a chamfer,
     a thread) leaves are not part of the part as meant.

3. **Keep the exact shapes from the CAD file.**
   - Today: import keeps a triangle mesh and one face number a triangle
     (`camcraft-import/src/step.rs`). Whether a face is a cylinder, a cone or a
     sphere, and what curve an edge is, is dropped. `Topology` knows only
     Plane or Curved, and Line, Circle (a fit through mesh points) or Curve.
     The setup's part is one merged mesh with no faces.
   - Costs: holes, bores and threads are found by fitting circles; tapered
     walls are missed; a curved top can read as a flat; arcs exist only where
     a circle could be fitted, and ellipses and splines never; rolling over a
     sharp edge is guessed from a 30° fold between triangles.
   - Change: carry each face's surface and each edge's curve from the kernel
     into `Topology`, and face numbers onto the setup's part. Fitting stays
     only for STL. This is also the first step to cutting from the CAD
     surface, and it lets shadows be built face by face (item 9).
   - Sure: high (read).
   - State, 2026-11-22 (decision 0044, local main): stage 1 carries the
     shapes; stage 2 has five readers use them (snapping and describing, drill
     holes, Bore/Circular/Thread walls, level circles for 2D cuts, picked
     edges as curves). Stage 3 (local main, 2026-11-22): the setup's part
     knows which face of which copy each triangle is; a flat is a face that
     is exactly a level plane, and a top (where the part stops rising) is
     named apart from it, so Flat no longer cuts a ring at a dome's crown
     while roughing keeps its level there. Open: a top is still found from a
     nearly level triangle; the true rule is the part's local highest places.
     State, 2026-12-03: stages 1, 2 and 3 are done (decision 0044, on main);
     next is rolling over a sharp edge in the drop, surveyed (PROGRESS.md,
     What is next, item 14).
     State, 2026-12-17: the open point now shows. SolidCraft's kernel draws
     `ops_3d`'s dome with no triangle level at its crown, so roughing on
     `passes`' pocket leaves 1.5 mm over the crown that it took off with
     ogeom's mesh (decision 0118, Programs).

4. **A toolpath made of passes that know what they are.**
   - Today: `Toolpath` is a flat list of moves (`path/toolpath.rs`). A pass is
     "the moves between two links". Nothing records whether it is a closed
     ring, its level, its region, which side the material is on, or whether it
     runs over the part or round it at a level.
   - Costs: ordering, linking, tabs, trimming and corner feeds each guess that
     back from geometry (a pass is closed if its ends are within 1e-9; its
     level is its first move's height). Many special cases in the linker and
     the ordering exist to recover it. One kind of move stands for three
     different things.
   - Change: a toolpath is a list of passes, each carrying its kind, closed or
     open, level, region, side and origin, with links between them. Every
     transform maps pass to pass.
   - Sure: high (read).
   - State, 2026-11-22 (decision 0046, local main): a fourth golden job,
     `fixtures/jobs/passes.camcraft`, holds whole programs for the settings
     that read a pass; a path keeps a span and facts for each pass beside its
     moves, told nothing yet, checked in every debug run. Found on the way and
     being fixed first: with drill cycles on, the post wrote a cycle for every
     hole in the drilling's report, a hole the holder check had skipped
     included. The path, not the report, is what may be posted. Fixed on
     local main (6fb7bb1): Drill says which hole each pass is, the holder
     check and the linker keep it, the post writes a cycle only for a pass
     that is exactly its cycle, and readback holds the program to the path. A
     second hazard went with it: a cycle's retract height under stock more
     than 2 mm over a rim was in the stock. Then (local main, 2026-11-22):
     every strategy but Scallop says what its passes are as it writes them,
     and every transform keeps it; no program moved. Then (local main,
     2026-11-23): the readers read it where it answers what they ask: pass
     ordering and tabs the level, tabs whether a pass is a ring, corner feeds
     and the linker's helix the side the material is on. No program moved.
     The rest ask whether a pass's ends meet, which the moves say exactly,
     and stay on that. A fifth fact came with it: a drilling's pass says it
     starts clear of the part, and the linker comes down onto it at rapid,
     where it fed 2 mm of air onto every hole after the first. Open: Scallop
     says nothing of its passes yet; and a ring the Top or Bottom cuts away
     in one place is still two pieces: joined into one it
     cut worse (two more lifts on the held Scallop band), since where rings
     begin was chosen before the trim. That belongs to item 8.
     State, 2026-12-03: stages 0, A1, A2 but for Scallop, B and C are done
     (decision 0046, on main); next is D, the joins saying what they are, and
     Scallop saying what its passes are (PROGRESS.md, What is next, item 4).

### Then: the engine's core questions

5. **One contact question that says where and how the tool touches.**
   - Today: the only question is a drop straight down, and it returns a
     height. No contact point, normal or face. Walls are invisible to it.
   - Costs: slopes by finite differences; a 16-direction search to find a
     wall; "beside the wall" as a separate query; contact-point boundaries
     missing in Scallop, Pencil, Project and Morph; level work built from
     shadows grown in bands half a tolerance apart, up to 4,096 of them, which
     refuses large balls at fine tolerances and grows with the triangle count.
   - Change: the drop returns height, contact point, normal, face and kind of
     contact; and a second question pushes the tool sideways at a height.
     Exact level slices come from that and replace the bands.
   - Sure: high that the bands and probes are patches round it; the speed
     gain is to confirm.
   - State, 2026-11-22 (decision 0049, local main): both questions are built
     and tested, exact, and nothing reads them yet. The drop says its contact
     (the point, the normal, what touched, resting or by the tool's side,
     held twice or not); "the tool moved straight until it first touches"
     is answered triangle by triangle, in any direction, on the gouge
     check's result that the drop on one triangle is concave. The plain
     drop is as fast as before; the contact drop takes 1.4 times as long.
     Tried, 2026-11-23: the survey's first three readers (the slope limit,
     the rings pulled onto walls, Pencil's creases), each written in,
     measured and taken back out: none asks quite what the contact answers.
     A ring's slope and where a ring meets a wall are about the part above
     the tool's level, which a drop's normal never sees and a level first
     touch confuses with the floor the tool stands on; Pencil ran nearly
     twice as fast but its lines moved past the tolerance. So the question
     itself wants one more answer first: a level move's first touch with
     what is above its level, apart from what it rests on. Readers after
     that, each measured as these were.
     State, 2026-12-03: that answer is built. A level move can ask where the
     part first rises above the tool, what it stands on left out, and the
     tool surface (decision 0050) reads it for every level vertex, as Scallop's
     rings and the 3D spiral do round a wall (decision 0049). Next, the fourth
     reader, Scallop's search for a wall (PROGRESS.md, What is next, item 5).

6. **One general tool, described once.**
   - Today: a cutter is a bullnose or a cone, each with its own exact
     mathematics, and the same tool is described four ways: for dropping, for
     level work, for the simulator and for the holder.
   - Costs: V-bits and chamfer mills were refused wherever a face is avoided
     (stage 1 lifted that) and still leave no stock (stock to leave only
     works inside the bullnose family); a thread mill is
     modelled as a cone; tapered ball, lollipop, dovetail and T-slot cutters
     would each need their own code.
   - Change: one tool as a convex profile of lines and arcs, dropped by one
     general solve, with stock to leave growing the profile itself.
   - Sure: high (read).
   - Planned in decision 0087, six stages. Stage 1 done on branch
     `tool-grown`: a cone grown by a clearance is held as the three convex
     pieces the fixtures already grew it to, one construction shared, so a
     V-bit or chamfer mill keeps clear of faces avoided; held by
     `fixtures/jobs/v-bit-avoid.camcraft`. Next, stage 2: the profile as data
     behind `Cutter`, equal to today's by `to_bits`.

7. **Material that can be more than one height a spot, asked through one door.**
   - Today: the stock is one height a column. Pocket clearing reads that grid;
     adaptive rebuilds its own outlines from earlier paths; finishing reads
     nothing. "Stock left" is measured straight up.
   - Costs: a flipped setup cannot start from what the first left; undercut
     tools cannot be simulated; rest finishing has no honest input; a skin on
     a steep wall reads wrong; patches make the two roughing models agree.
   - Change: columns that hold several intervals (or a similar volume), one
     service every strategy, the linker and the checks ask, and stock left
     measured square to the surface.
   - Sure: high for the single height (read); the two models disagreeing is
     to confirm.
   - State, 2026-12-07: built as
     [decision 0079](docs/decisions/0079-material-beneath-the-top.md):
     a column holds what lies beneath its top, and a setup can start from
     the material another left (`starts_from`, 0.17.0; held by
     `fixtures/jobs/two-sides.camcraft`). Not yet: undercut tools, and stock
     left measured square to the surface for every reader.

8. **Decide where a pass may run when it is laid, and plan moves between passes in one place.**
   - Today: a strategy lays its passes, then separate steps cut them for
     heights, avoided faces and the holder, then order them, then link them.
     Entries and transitions are made in about nine places.
   - Costs: a strategy's own order and seam are broken after it chose them;
     fitted arcs turn back into chords; ordering cannot see which links will
     lift; a fix to an entry lands in one copy.
   - Change: one "where may a pass run" answer given to the strategy; one
     planner for entries and transitions; ordering that scores candidates
     with the linker's own tests. Needs item 4.
   - Sure: medium to high.
   - Two cases found 2026-11-22, both refused by their checks today, both
     from the holder pass running after the strategy's own care: a Parallel
     pulled away from a wall falls 4 mm at cutting feed where the shank comes
     off the wall's top (CC105); a Scallop trimmed then smoothed still has the
     shank 0.27 mm into the material (CC108). Written up in decision 0046.
   - Found 2026-11-23: two decisions here turn a micron into millimetres.
     Moving every ring point by under a micron moved one Parallel program by
     3.1 mm and two Contours by 0.8 mm. (a) Pass ordering picks the nearest
     start; up and down a wall the stretch a level above and the one a level
     below are equally near by construction, the last micron picks, and
     every link after follows. (b) The linker drops the full tool at a pass
     end or a lead's top that lies exactly a tool radius from an upright
     wall, where the drop jumps by 7 to 27 mm. Two plain fixes were built,
     measured and taken out: ties within the tolerance given to the pass
     laid first (cured the Parallel under the test, but two to three more
     lifts on three held programs, since real near-ties got the worse walk),
     and the slimmer tool at those points (13 more lifts on a Spiral: beside
     a wall is meant to count as off the part). What is left to try: keep a
     strategy's own order for stretches it laid in order, and ask those
     points with the tool grown by the tolerance. Belongs with the one
     planner above, not as patches.

9. **One mechanism for steep ground under the from-above finishes.**
   - Today: Parallel, Spiral, Radial and Morphed Spiral space passes seen from
     above, and wall rings start only at the plunge limit, 84°.
   - Costs: between about 45° and 84° nothing covers the spreading: passes are
     twice the stepover apart along the surface at 60°, nearly three times at
     70°. Scallop's rings below the part are a second, separate wall
     mechanism.
   - Change: split steep from shallow by the cusp it would leave, with one
     wall mechanism shared by every finish. Uses items 1 and 5.
   - Sure: high (read).

### Round the engine

10. **A saved job that fixes its own meaning.** Format version 1 and no
    converter; a setting equal to today's default is left out of the file, so
    a later build reads a different value; neither the job nor the program
    says which build made it. Change: write resolved values, stamp the build,
    migrate by version. Sure: high.
    State, 2026-11-22 (decision 0047, local main): what a file of format N
    means never changes. Format 1's defaults are recorded (274 settings a
    file may leave out) and a test holds the code to them; a file is read
    step by step from its format to the build's, one newer than the build is
    refused; a saved job says which build wrote it. Saved files are no
    longer, and hand-written ones stay terse. Still open, and it is item 11:
    many settings left out are worked out when the job runs (a ramp feed
    from the cutting feed, lead sizes from the tool, a drill's angle), by
    code the snapshot does not see.
    State, 2026-12-03: the job file is format 2 (decision 0075, NC
    programs); a format-1 file is read through one step, and format 2's
    defaults are recorded beside format 1's.
    State, 2026-12-07: the job file is format 3 (decision 0081, the post is
    the machine's), read from format 2 through a second step, its defaults
    recorded beside the others.
    State, 2026-12-08 (decision 0085, branch `settings-resolve`): the
    settings worked out when the job runs are worked out in one function,
    `Operation::resolve`, and what it gives for each strategy with the
    reference tools is recorded (`crates/camcraft-job/job-resolved/`) and
    held by a test, as the defaults are. The rest is item 11.
    State, 2026-12-10: the job file is format 4 (decision 0091, layouts),
    read from format 3 through a third step, its defaults recorded beside
    the others.
11. **One description of each setting.** A setting is written by hand in about
    ten places (the file, defaults, validation twice, the engine's parameters,
    the panel, help, the docs). Change: one declared entry a setting, the rest
    generated or checked from it. Sure: high.
    First piece, from item 10's hole: one function that resolves an
    operation with its tool and job to every value the run uses, nothing
    left to work out later, read by every part of the engine, and recorded
    for each strategy with a few reference tools. Waits for the gouge fix,
    which is in the files that read settings.
    State, 2026-12-08 (decision 0085, branch `settings-resolve`): that first
    piece is built in core. `Operation::resolve` gives `Resolved`, held to
    its record; the run's `Work` carries it, and the linker, the run's own
    steps (traverses, tabs, smoothing, corners, order, the holder, slopes,
    sweep) and every strategy's paths read it. The smoothing slack is one
    function (`job::total_tolerance`), the session's two copies calling it.
    State, 2026-12-08 (branch `settings-readers`): the session's readers
    and the app's operation panels read `Resolved`, the session from the
    run's result (`OperationResult::resolved`), a panel resolving once a
    frame; the words a panel says a rule in are kept beside the rule. The
    four places that disagreed with core are set right: the app's engraving
    depth, its slot ramp stepdown, the scorecard's stepdown (no figure
    moves) and the help's optimal load.
    Then the raw operation is taken out of the run's `Work`, which keeps
    its name and reads every setting as it resolves; the target finders,
    the gouge check, the holder's watch and a result not made read
    `Resolved` too, and the accessors are private to `job` but the stock to
    leave and the least stock to leave, which the app reads without a tool.
    Stage 2 is in (branch `settings-entries`): each of an operation's
    settings, for every strategy, is one entry in `entries`, which the
    quantity table, the simple range checks, the panels' words for an empty
    value, the tab a check opens and a reference table in docs/jobs.md are
    read from; tests hold the format record, serde's names, the panels'
    labels and help, and the docs to it.
12. **Regeneration decided in the session, stage by stage.** What is worked
    out again lives in the app and compares whole operations, so a feed
    change recomputes passes and a small tool added anywhere re-cuts
    everything. Change: keys a stage (passes, links, feeds), owned by the
    session, shared with the command line. Sure: medium to high.
    State, 2026-12-08 (decision 0086), stage 1: whether a run stands is
    decided by stage keys the session writes (`camcraft_session::runs::stage`),
    stamped on each run and compared in the app with the keys of the job as
    it is now, made once for each state of it; the app's hand-written
    comparisons are gone. Stage 3: an adaptive clearing's passes are kept
    by what its setup starts from, as a fresh run makes them; a run is
    linked again when its material's grid changes (a narrower tool added).
    Stage 2: the plans and the pass cache are in a session store
    (`camcraft_session::runs::store`) the app holds for each setup and the command
    line for each time it is run. Stage 4: the read-off is a function of its
    own, called alone on the last run where only the material, the machine's
    motion or spindle, or the post changed. Stage 5, 2026-12-24 (decision
    0130): a changed feed keeps an operation's own paths; 2026-12-25 (decision
    0131), its cut into the stock too.
13. **A machine.** Nothing knows travel, feed or spindle limits, the tool
    changer or the table; the rapid rate is a constant in the app; fixtures
    have nowhere to live. Change: one machine a setup, read by the checks, the
    time estimate and the post. Sure: high.
    State, 2026-12-03, part done: a machine says how it moves (top speeds,
    accelerations, junction deviation; decision 0053) and the fastest feed a
    program may ask (0070); a library of machines holds each one's spindle,
    nose and whether its tools have holders of their own (0055); and the
    machine is an NC program's, not a setup's, a setup generated once for
    each machine that cuts it (0075). Not yet: travel, spindle limits, the
    table, fixtures.
    State, 2026-12-07: a machine may say its spindle's slowest and fastest
    speed, its power and the speed it has all of it from, whether it
    reverses, the coolant it has and whether it roughs conventional; the
    checks fail a speed outside its range (CC118) and a counter-clockwise
    tool on a spindle that cannot reverse (CC119), and note coolant it lacks
    (CC250); the app edits them on a Spindle tab. Fixtures are done (0080).
    The post is the machine's (0081). A cut in a metal that asks more torque
    than the spindle has is noted (CC251, decision 0083). Not yet: travel,
    the table.
14. **A program for a setup, and controller differences as data.** One
    operation is one program, each with its own start and end; a controller
    that differs in more than formatting needs code. Sure: medium to high.
    State, 2026-12-03: a program for a setup is done, the tool changed inside
    it (decision 0074), and since 0075 it is an NC program's `files`.
    Controller differences as data: not established.
    State, 2026-12-07: `files` can be one for each tool too (decision 0083,
    stage 6). A control with no tool change, no end word and no helical
    arcs was added as a profile, with three new switches in the post crate
    and no code of its own: the differences so far are data.
15. **Proof of identical output.** DONE on local main 2026-11-21 (decision
    0043): a run works on the threads it is given, each determinism test
    really runs on one thread and on eight, whole programs of three jobs
    (nine by 2026-12-07, thirteen by 2026-12-10) are
    held by checksum for Windows and for Linux, and `scripts/golden-linux.ps1`
    runs the Linux side in WSL. Found: output was already identical on any
    core count; Windows and Linux differ in five of eleven programs because
    their maths libraries differ in the last digit. As it was: Three of the four determinism tests
    probably do not vary the thread count they claim to; there are no whole
    programs held byte for byte; nothing compares platforms. Change: an
    explicit thread count for a run, whole-job golden programs, and the same
    check run locally on Windows and in WSL's Linux. No CI: Dan, 2026-11-21,
    "do it locally for now". Sure: medium (to confirm by running).
16. **Warnings as data.** Engine warnings are free text. Sure: medium.
17. **The STEP kernel.** Held at an old version for its licence and dropped
    after meshing; it refuses some parts below 0.04 mm. Evaluate a
    permissively licensed kernel, and keep the kernel's model with the part
    (item 3 needs it). Sure: medium.
    State, 2026-12-17: STEP import is SolidCraft's kernel, solidcore,
    Apache-2.0, pure Rust (decision 0118); each face keeps its surface and each
    edge its curves (decision 0044), and the user's parts ogeom refused read.
    `bowl_01` is refused at 0.0025 mm until the kernel's planner lifts its
    bounds (tangency-labs/solidcraft#34645). Keeping the kernel's model with
    the part (item 3) is still to do.

### Sound: leave alone

The exact drop on triangles as the source of every point. The 2D boolean
engine in integer ticks. The import checks. The crate graph that keeps G-code
out of the engine. One toolpath feeding both the post and the simulator, and
the posted program read back independently. Fast marching itself. The ring
nesting tree. Symbolic heights. Whole-job undo. Millimetres everywhere with
units only on display.

### Order

1 is under way. 2 and 15 are started alongside it (2026-11-21): 2 because it
is about safety and is small, 15 because every later change is proved by it.
Then 3 and 4, which most of the rest build on. 5 and 6 before 7. 8 and 9 after 4 and 5.
The items round the engine can go in between, 10 and 15 first.

State, 2026-12-03: 2, 10 and 15 are done; 3 and 4 are done but for the
points their notes leave open; 1 is done another way for Scallop (decision
0050); 5 has its answers built and readers to come; 13 and 14 are part
done. 6, 7, 8, 9, 11 and 16 have no decision record yet, and engine
warnings are still free text; how far 12 has gone is not established here.

State, 2026-12-07: 7 is built as decision 0079, and 13 and 14 have moved on
as their notes say. 6, 8, 9, 11 and 16 still have no decision record.
