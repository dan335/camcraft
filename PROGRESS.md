# Progress

camcraft 0.29.0, updated 2026-12-30.

What camcraft does: each of its 3-axis milling operations, and the settings,
tools, setups and posts a job on a router or a small mill uses; then what comes next, what the
simulator cannot check, and the open questions.
[CHANGELOG.md](CHANGELOG.md) says what each release brought.

> [!WARNING]
> **Programs from camcraft are known to have been cut on one machine only.**
> Since 2026-12-01 the owner has cut wood with them on his own machine, and
> the first cut came out as intended. No other machine or controller is
> known to have run one. Every row here is done in the software and checked
> against a simulated part; a row says nothing of how it cuts on a machine.
> See
> [What the simulator cannot check](#what-the-simulator-cannot-check).

- **done**: does what it is for, with the settings a 3-axis job uses.
- **partial**: works, with what is listed beside it.

*Tested on* a part means a test runs the operation, as a new one starts and in
the cases named, on one of the parts in [fixtures/step](fixtures/step/README.md)
(`ops_block`, `ops_2d`, `ops_engrave`, `ops_3d`), and holds it to camcraft's own
results: every check passes, nothing gouges, and the lifts, the length fed and
the simulated stock left are as camcraft's own run recorded them. Some kinds
of work are [not planned](#not-planned).

| Area                                          | Done | Partial |
|-----------------------------------------------|-----:|--------:|
| [2D operations](#2d-operations)               |    1 |      10 |
| [3D roughing](#3d-roughing)                   |    0 |       2 |
| [3D finishing](#3d-finishing)                 |    0 |      13 |
| [Drilling](#drilling)                         |    5 |       1 |
| [Shared settings](#shared-settings)           |   12 |       3 |
| [Linking and entries](#linking-and-entries)   |    4 |       1 |
| [Models](#models)                             |    6 |       2 |
| [Setups and stock](#setups-and-stock)         |    7 |       5 |
| [Tools](#tools)                               |    9 |       1 |
| [Simulation and checks](#simulation-and-checks) |  7 |     1 |
| [Posts and programs](#posts-and-programs)     |    8 |       2 |
| [App](#app)                                   |    9 |       2 |
| [Project](#project)                           |    8 |       1 |
| **All**                                       |   76 |      44 |

## What is next

Roughly in the order they matter:

1. **Adaptive clearing without hacks**
   ([decision 0066](docs/decisions/0066-adaptive-clearing-without-hacks.md)):
   every guard, cap and fallback replaced by what it stands for, measured
   on made-up parts built to provoke each. Stage 1 is done: each is counted
   and told, and the proof parts and the held jobs give the baseline. Stage
   2 is done: a guard that changed the path is noted (CC247), and what was
   left with its place and why (CC248); the level and tile bounds refuse.
   Stage 3 is done: fine levels evenly up to the level above. Stage 4 is
   done: stay-down routes over every corner in reach, by chord, with no cap,
   kept off the stock. Stage 5 is done but for the ramp on the true
   middle line, which waits on the middle line's trace of a thin strip: the
   largest helix that fits, exact slot eligibility, a slot's ramp from the
   end nearest the tool. Stage 6 landed only the limit, derived: steps by
   the chord and the load, and tolerances from the job's, made programs
   slower on the machine and are measured in the record, not landed. A path
   is now judged by a scorecard of what adaptive clearing is for
   ([decision 0069](docs/decisions/0069-what-adaptive-clearing-is-for.md),
   proposed): never over the limit, nothing reachable left and the skin even
   square to the part, no guard; efficiency against the load by the stepdown
   by the feed; where the time goes; the chip. The ways in now take no more
   than a pass
   ([decision 0072](docs/decisions/0072-an-entry-takes-no-more-than-a-pass.md)),
   and each step is steered by the width of its cut square to the way it
   goes rather than its arc
   ([decision 0073](docs/decisions/0073-steer-by-the-width-of-cut.md)).
   A level's stock is now held exactly, and every cut, start, link and way
   down is read from it
   ([decision 0129](docs/decisions/0129-adaptive-clearing-on-the-exact-stock.md)).
   The feed from the cut is built as a setting, off to start
   ([decision 0070](docs/decisions/0070-feed-from-the-cut.md), proposed): a
   cut narrower than the load fed as far as brings its chip back to the
   load's; it needs a machine, and goes at the machine's fastest feed, which
   a machine may limit, along the stretches of the ways across that its
   record of the stock vouches are in air. A move that takes more than
   the load along itself is fed slower, always (0070, amended). Next, how a pass starts and
   steers where the load cannot be had, beside stock thinner than the
   load, where steered by the width passes go round on the spot and leave
   crumbs, accepted or rejected by the scorecard.
2. **Scallop on a view of the part along the surface**
   ([decision 0042](docs/decisions/0042-a-view-of-the-part-along-the-surface.md)):
   a triangle mesh of where the tool rests, its edges about a pitch long
   along the surface, in four stages. Stages A and B are done: a line of the
   field carries what the field knows, and the ground is a mesh of its own,
   built from the grid one for one, Scallop's arithmetic on the grid moved
   onto it; nothing it cuts changed. Stage C1 is done: nothing about a line
   of the field is asked from above. The rest of stage C and the rings below
   where the tool leaves the part are done another way: the ground is the
   surface of places the tool's tip can be, built from exact drops and
   level moves, walls and the flank faces of it, and the rings down the
   flank are the field's own
   ([decision 0050](docs/decisions/0050-the-tool-surface-from-exact-crossings.md));
   the march takes any causal update at any corner
   ([decision 0048](docs/decisions/0048-the-march-on-any-triangle.md)).
   Outside in, the rings wholly down the flank are cut first, top down, as
   the surface's build marks them, and a link beside the part may rise onto
   it where the tool keeps out of it. Next: the step outside in from the ring
   at the Bottom onto the part staying down, by the way over the part; the
   time the surface takes to build; a zone measured from every edge of it
   (stage D1); and, on evidence only, vertices on the surface's creases, a
   slot the tool barely fits and the heat method.
3. **The 3D spiral**
   ([decision 0051](docs/decisions/0051-one-spiral-that-follows-the-edges.md)):
   one continuous spiral over the part, its turns following the edges and
   ovals round the middle of a floor, the stepover a maximum. It is in the
   job file, the app and `camcraft post`, held whole on a made-up dish, and
   reviewed by the owner, as are adaptive clearing, the grain finish, contour
   and facing (`camcraft_job::REVIEWED`); the others, offered in the
   app's Untested group and marked untested
   ([decision 0084](docs/decisions/0084-untested-operations.md)), are gone
   over one at a time. With smoothing on, its moves are
   fitted with arcs that join tangentially. Next: laying that follows the
   spiral as drawn over a floor narrower than its own steps, where today a
   pass runs out sideways and doubles back (TODO.md, found 2026-12-21, on
   main too). On evidence only: evening
   out its spacing, sharp edges that are no rim flat crossed without a corner, a
   floor whose deep places a channel narrower than the tool joins refused
   rather than cut in pieces, floors with two peaks, and parts nearer than
   the tool's diameter, whose ground is one piece round both.
4. **A toolpath made of passes that know what they are**
   ([decision 0046](docs/decisions/0046-passes-that-know-what-they-are.md)):
   each pass saying whether it is closed, how it lies, which side its
   stock is on and which area it is in, so ordering, linking, tabs, trims
   and corner feeds stop guessing it back from the geometry. Stages 0 and A1
   are done: a job holding the settings those touch byte for byte, and a path
   that keeps a span for each pass beside its moves. A drilling's holes are
   the first told: the holder check and the linker keep what they are, and
   drill cycles are posted from them. A2 is done but for Scallop: each
   strategy says what it knows of its passes. B is done: every transform
   keeps what its passes are told, and drops what is no longer true of a
   piece. C is done: corner feeds and the linker's helix read the side each
   pass's stock is on, tabs whether a ring closes at the deepest level,
   and ordering the level a pass is cut at, each working it out from the
   moves only where a pass says nothing; no program changed. Ordering's
   other end, the holder's trim and the linker's ramp and level link ask
   what the moves answer exactly, and stay as they were. A drilled hole says
   its pass starts clear of the part, and is come down to at rapid onto its R
   plane, every hole called from the same R as the first. Next, D, the joins
   saying what they are, and Scallop saying what its passes are.
5. **Readers of where and how the tool touches**
   ([decision 0049](docs/decisions/0049-where-and-how-the-tool-touches.md)):
   the drop now says the point it touches, which of a face, edge or corner,
   the normal there and where the tool is held twice, and a straight move
   where it first touches the part, resting or by its side, exactly. The
   places that work these out by other means, slopes by
   differences, the sixteen-way search for a wall, Pencil's sheets, the level
   bands, are listed there, simplest first. The first three were tried and
   none kept, each measured there: a slope range's slope, which on Contour
   is a level first touch's side contact and not a drop's normal; the pull
   onto a wall at a level, which asks for the part above the level, a first
   touch that leaves out what lies at it; and Pencil's sheets, faster, but
   with lines moved past the tolerance. A level move can now also ask where
   the part first rises above the tool, what it stands on left out (the
   first entry), which the surface of places the tool's tip can be reads for
   every level vertex (decision 0050) and the laying of Scallop's rings and
   the 3D spiral reads round a wall, as the ground's classes read what holds
   the tool at a drop.
   Next, the fourth, Scallop's search for a wall, with the work there.
6. **Slot clearing tried on the machine**
   ([decision 0052](docs/decisions/0052-open-an-area-along-its-middle.md)):
   adaptive clearing goes into a closed area along a slot down its middle,
   round it in a channel, and clears out from it: on a user's bowl the
   roughing is 60 % shorter by a simulator fitted to the machine. It is a
   switch to try, off to start; the slot is a full-width cut, and nothing
   has been cut with it. Next, on evidence from cutting: the depth a lap;
   then a pocket spiral of the pocket's own shape, so its ends need no
   passes across and moves back.
7. **The tool's load at the speed the machine reaches**: a model of the chip
   each tooth takes, in stages. Stage 1 is done: a machine may say how it moves,
   and each move's speed and time on it are planned
   ([decision 0053](docs/decisions/0053-how-a-machine-moves.md)). Stage 2a is done: the
   chip thickness on every move at that speed, from what of the tool the
   simulated stock holds, against a maker's window for the bit, in the
   run's report and two notes
   ([decision 0054](docs/decisions/0054-the-chip-a-tooth-takes.md)). The
   app reads it on every run, says what the tool does under the playhead and
   colours the path by its chip, the speed reached or the depth of cut
   ([decision 0056](docs/decisions/0056-what-the-tool-did-in-the-app.md),
   stage 1), and its analysis, in the dock across the window, gives figures,
   graphs on the timeline's time axis and the flags for the operations
   chosen
   ([decision 0057](docs/decisions/0057-the-analyze-tab.md)), and whether
   each path makes sense, measure by measure, noting CC241 to CC246
   ([decision 0058](docs/decisions/0058-does-the-path-make-sense.md)), and
   sets two cuts side by side, a reading kept against now or two operations
   ([decision 0059](docs/decisions/0059-two-cuts-side-by-side.md)). The stock
   says what it is made of and which way its grain runs, the window is that
   kind of material's, and walls cut against the grain are noted (stage 2b's
   first half, [decision 0061](docs/decisions/0061-what-the-stock-is-made-of.md)).
   A stock can be a metal, its chips held to the metal's own window, and a
   cut in it says the power and torque it asks of the spindle and how far it
   bends its tool, noting CC251 to CC253 (stages 1 and 3 of
   [decision 0083](docs/decisions/0083-metals.md); its stages 2, 4, 5, 6 and 7,
   the machine's spindle, speeds and feeds from the material, paths and
   defaults for metal and one file a tool, are built too: a tool's preset
   for a metal is worked out within the spindle and the bend where it has
   none, and the System library has tools for metal; a drill's is worked
   out by the revolution, holes are pecked by their depth, holes through
   drilled through, holes spotted, and a dwell is posted as a pause); wood
   has no power,
   the one figure found for it too loose to act on. Next for metal: a held steel job
   (stage 8). Nothing camcraft writes has cut metal yet.
   Next, what a roughing leaves;
   a user's own window, from test cuts where a user makes them; and
   pocket clearing's micron-long steps, which the planner takes for corners
   and the chips for stops.
8. **Cut on more machines.** Programs have been cut on one machine, since
   2026-12-01; none yet on a machine with another controller, and no canned
   drilling cycle on any. See
   [What the simulator cannot check](#what-the-simulator-cannot-check).
9. **How high a machine can lift.** Fixtures on the setup are done
   ([decision 0080](docs/decisions/0080-fixtures.md); see
   [Setups and stock](#setups-and-stock)), but nothing knows a machine's
   travel, so a fixture taller than the machine can clear is found only
   when run.
10. **3D finishing's links past a face avoided**: the pieces a face avoided
   cuts are now plunged onto, and taken the nearest next by Parallel and
   Spiral
   ([decision 0034](docs/decisions/0034-entries-and-order-of-the-finishes-over-the-part.md)),
   but most of what still lifts is a link that would rest on the face
   avoided, which could turn back at its clearance and stay down instead; and
   Scallop's lifts between the pieces its outer boundary cuts a ring into
   ([decision 0035](docs/decisions/0035-scallop-over-every-slope.md)); and
   the rings climbing an off-centre pocket's rim, as before zones, where
   the zones round it cannot all close their rings, until a zone is measured
   from every edge of it ([decision 0039](docs/decisions/0039-scallop-zones-at-a-sharp-rim.md)):
   what item 2's stage D1 is for. The blended rings nearest where the tool
   leaves the part no longer bob
   ([decision 0050](docs/decisions/0050-the-tool-surface-from-exact-crossings.md)).
11. **Surface groups for roughing**: deciding what adaptive and pocket clearing
   should do with a face machined or avoided, then doing it.
12. **A stock carried from one setup to the next**, so what a top setup
   leaves carries to a flipped bottom one, or to one stood on a side
   ([decision 0079](docs/decisions/0079-material-beneath-the-top.md)). The
   stock holds what lies beneath its tops and the sweep cuts through it
   (stage 1); the simulator builds a later setup's start from the setups
   before it, on a grid laid on the earlier one's (stage 2); a setup's
   `starts_from` setting is read and checked, and the order setups must run
   in worked out from it (stage 3a); a run, the command line and the held
   programs start such a setup from what the setups before it left, after
   them, and CC116 fails it where one of them did not pass (stage 3b, with
   `fixtures/jobs/two-sides.camcraft`); the app sets it on the setup's
   panel, generates such a setup after the setups it starts from, waiting
   for them and made again when one of them changes, and plays it back from
   what they left (stage 4); the viewport and playback draw what lies
   beneath the tops, shaded, and say where columns are drawn filled (stage
   5); every reader that asks how much stock there is reads what is
   beneath, and pocket clearing and adaptive clear a level only where
   stock stands between it and the level above (stage 6); a carried
   block stands on its own bottom, with no wall past its edge, and a setup
   starting from one with nothing to generate is refused; such a setup is
   laid out on its stock as it stands, its heights, work zero and the
   stock's box measured on what the setups before it left
   ([decision 0108](docs/decisions/0108-the-stock-as-it-stands.md)); next,
   the other strategies, which still plan over the tops.
13. **Exact slicing of the offset surface** for Z-level work
   ([decision 0003](docs/decisions/0003-grids-only-for-stock.md)).
14. **Exact shapes from the B-rep**, rather than fitted to the tessellation's
   points: a STEP model carries them, and snapping, describing, holes,
   bores, threads, level circles and arcs, picked edges and the part's
   flats read them; rolling over a sharp edge in the drop is next, surveyed
   ([decision 0044](docs/decisions/0044-exact-shapes-from-the-kernel.md),
   stage 3).
15. **The grid check as a picture only**: once CC112 has run on real jobs, CC107
    could stop failing a program and only show the stock; and a declared
    cut's own faces added to the part as meant, so a cut below the middle of a
    wide chamfer is found too
    ([decision 0045](docs/decisions/0045-a-gouge-check-on-the-part-itself.md)).
16. **A feed change that keeps its paths** (done, 2026-12-24)
   ([decision 0086](docs/decisions/0086-a-run-is-kept-by-what-each-stage-is-made-from.md),
   stage 5, built as
   [decision 0130](docs/decisions/0130-feeds-written-after-the-paths.md)): a
   strategy says how each move is fed, not how fast, and the numbers are
   written as its passes are made, so a changed feed keeps an operation's
   own paths; a setup that starts from it keeps its cuts, but where the
   operation is smoothed or cut by the grain. Linking, cutting the stock and
   reading what the tool meets are kept too, by where the tool goes (done,
   2026-12-25,
   [decision 0131](docs/decisions/0131-a-cut-kept-by-where-the-tool-goes.md)),
   so a changed feed redoes none of them. Not done: reading a setup that
   starts from another again alone when only what its stock is made of
   changes.
17. **One tool, described once**
   ([decision 0087](docs/decisions/0087-one-tool-described-once.md)): a
   tool as one convex profile of lines and arcs, today's four forms kept bit
   for bit, a general drop only for what is none of them, stock to leave
   growing the profile, in six stages. Stage 1 is done: a cone grown by a
   clearance is held as three convex pieces, so a V-bit or chamfer mill
   keeps clear of faces avoided. Next, stage 2, the profile as data behind
   the cutter; tapered ball mills come with stage 5.
18. **Layouts**
   ([decision 0091](docs/decisions/0091-layouts.md)), approved 2026-12-09:
   a model is only a shape; a layout owns its stocks and the models laid
   in it, each with its position, rotation and scale; a setup holds layouts at
   places on the bed, the same one more than once where wanted, so a model
   can stand differently in each setup and several of one board can be cut
   at once. Built in five stages: format 4, with its
   step from format 3, layouts in the core, the session, the command line
   and the app; a setup holds its layouts at several places, each its own
   way up, and a setup that starts from it starts each place from what was
   cut at it; blocks apart are each cut whole, one after another, a rapid
   at the clearance height between them, and the gaps between them hold
   no stock; two held jobs, two layouts in two setups and one layout at
   four places turned over, each finished; no older program moved; and the
   app edits a setup's places, makes, duplicates and removes layouts, puts
   a model into several, and shows a model or a layout alone. All five
   stages are done. What is left is the record's *Not done*: one program
   repeating a setup at several work offsets, a place's position from a
   formula, a model pinned by hand on a sheet that arranges the rest, a
   path worked out once and repeated at each place, a place at an angle. A
   model laid more than once in one layout, and a model repeated in a row or
   a grid, came with
   [decision 0114](docs/decisions/0114-a-model-in-a-layout-more-than-once.md)
   (2026-12-16).
19. **What the view, the panel and the dock show**
   ([decision 0093](docs/decisions/0093-what-is-shown.md)): each part of
   the window has one job, in five stages, all done. Stage 1: one way to
   select, the view keeping what it showed for a thing with no shape, a
   caption naming it, nothing of a hidden setup on screen or playing, a
   *go there* selecting its operation, a model added selecting it as its
   layout lays it, and the machine whose run is shown a choice of its own.
   Stages 2 and 3: one Simulate switch for the job in place of each setup's
   three tabs, the panel always the selection's, a dock with the transport,
   what is at the playhead and the analysis, its graphs under the timeline
   on one time axis. Stage 4: the dock the window's width, and the Show box
   the view's Display panel, the tree the whole left column. The tree's
   share: a right-click selects its row, the setup shown is the one in
   bold, and the operation the playhead is in is marked. Generating is
   shown as bars over the foot of the view, overall, by setup and by
   operation, the dock kept still (0103), and on the tree's rows; the card at the foot of an operation's panel is gone.
   Stage 5, the documents, brought up to date before 0.23.0. Left for the
   owner to say, outside the plan: selecting by a click in the view, and
   the checks in the dock beside the analysis in place of their window.
20. **Cut by the grain**
   ([decision 0097](docs/decisions/0097-cut-by-the-grain.md)): tear-out at
   corners and chips on a bowl's sides where the edge lifts fibres rising out
   of the surface, in six stages. Stages 0 and 1 are done: one measure of
   how every cutting move meets the grain, on sloped ground as on walls,
   tried on plain shapes; the toolpaths coloured by it, and the figures in
   the analysis and the JSON report, changing no program. Stage 2 is done:
   a switch on each finish, **Use grain direction**, off unless switched
   on, feeds it slower through its against stretches, by how strongly and
   how it travels, never so slow the chip rubs where flutes and speed are
   known (CC255 where there is no grain to use; held on
   `fixtures/jobs/grain-eased.camcraft`). Stage 4 is done: with the switch
   on, contour, 2D profile and 2D chamfer start each pass round a wall on
   long grain and cut first, on their own, the outside corners where the
   edge would run out of end grain, a contour each such corner at every
   level one after another; a ramp finish starts each wall on long grain
   (held on `fixtures/jobs/grain-walls.camcraft`). Stage 3 is done
   ([decision 0107](docs/decisions/0107-a-finish-cut-both-ways-climbs-against-the-grain.md)):
   with the switch on, a finish that cuts both ways turns each ring the way
   that climbs more of it against the grain and cuts each stretch still
   conventional against it on its own, backwards (held on
   `fixtures/jobs/grain-both.camcraft`). Next, behind the same switch:
   holes' last passes eased; a note on roughing, whose own exit at weak
   corners is not addressed.
21. The work offset manager in the toolbar; tool libraries that carry holders.

## 2D operations

| Feature              | Status      | Notes |
|----------------------|-------------|-------|
| Face                 | done        | Tested on `ops_block`. Direction, pass extension, stock offset, padding on each side, multiple depths. Blocks that stand apart are faced each on its own, nearest next, no pass crossing a gap ([0091](docs/decisions/0091-layouts.md)). Every pass end runs on until its strip is cut, at any angle. Both ways turns from pass to pass along a half circle, at an angle two arcs and a straight, no further off than the pass extension ([0076](docs/decisions/0076-facing-turns-along-a-half-circle.md)). |
| 2D Contour           | partial     | Tested on `ops_block`. Outside, inside or on; rides over the layout's tabs; leads; helix, plunge or ramp in; finishing and spring passes (not yet on a held job); multiple depths; rings follow round edges as arcs ([0005](docs/decisions/0005-2d-profile-and-pocket.md), [0006](docs/decisions/0006-2d-linking-and-arcs.md)). |
| 2D Pocket            | partial     | Tested on `ops_block`. Finishing passes with leads; helix, ramp or plunge in. Floors that touch are each cut to their own ([0005](docs/decisions/0005-pocket-rings.md)). |
| 2D Adaptive Clearing | partial     | Tested on `ops_2d`'s pocket with an island and its notch open to two sides, the stock flush with the part there so the notch is open to air. A 2D pocket's areas, picked or the silhouette, each cleared by 3D adaptive's engine at the pocket's levels: to each floor in one, or multiple depths, whole or even; islands cut round; open pockets found where the outline runs along the part's edge, and entered from outside the stock; optimal load, minimum cutting radius, slot clearing, direction, order by depth or area, helix or plunge in, stay-down level, clearance and lift ([0024](docs/decisions/0024-chamfer-and-2d-adaptive.md)). |
| Slot                 | partial     | Tested on `ops_2d`'s two slots with a tool narrower than them and one as wide. Closed slots picked by the edges round their floors, or their floors: straight, curved or several of either; the middle only, a narrower tool leaving the walls; ramped from the ramp clearance height back and forth along the whole middle, each leg no more than half the maximum ramp stepdown, then once along the floor; multiple depths; repeat finishing pass, backoff, preserve order ([0023](docs/decisions/0023-slot-and-trace.md)). |
| Trace                | partial     | Tested on `ops_2d`'s two V grooves, on the curve. Picked edges followed, open or closed, joined end to end, a click taking the smooth chain; on the curve or beside it left or right; axial offset, pass extension, maximum angle, multiple depths with number of stepdowns, by depth or by curve, both ways, repeat, preserve order, keep tool down, vertical lead-in and lead-out ([0023](docs/decisions/0023-slot-and-trace.md)). |
| Thread               | partial     | Tested on `ops_2d`'s through and blind holes, as a new one and with a pitch diameter offset of a millimetre, the holes bored first. Holes picked by their walls, threaded with a single-profile thread mill from each wall's bottom to its top: down the centre, a straight and a helical arc onto the thread, the helix at the pitch in half turns, the same off and back to the centre; pitch (the tool's), pitch diameter offset, right or left hand, climb or conventional, multiple passes, helical or level leads, lead to center. The thread cut into the wall is held by the checks as cut on purpose, and anything deeper is a gouge; a helical lead that reaches into a blind hole's floor is said (CC224) and fails the part check ([0026](docs/decisions/0026-thread.md)). |
| Bore                 | partial     | Holes and bosses picked by their walls, from each wall's top, or the top of the stock standing over it, to its bottom; pitch or ramp angle, stepovers, finishing passes, repeat, leads and lead to center, climb or conventional ([0022](docs/decisions/0022-bore-and-circular.md)). Tested on `ops_2d`. A wall is the cylinder the model says it is, a boss or a hole by which way it faces ([0044](docs/decisions/0044-exact-shapes-from-the-kernel.md)). |
| Circular             | partial     | Holes and bosses picked by their walls, cut level by level, whole or even stepdowns, each pass down its lead and lifted out after; stepovers, repeat, leads and lead to center, climb or conventional ([0022](docs/decisions/0022-bore-and-circular.md)). Tested on `ops_2d`. |
| Engrave              | partial     | Tested on `ops_engrave`, a plate with a triangle, a stroke and a rectangle sunk into it, the three together and each alone. Shapes picked by their rims or floors, islands too; the V's flank on the outline, round a wide shape at the depth, along a narrow one's middle, up into corners sharper than the sharp corner angle; depth (0.95 of the flank to start), flat tips, multiple depths; a shape sunk less deep than the V goes is said (CC223) and fails the part check ([0025](docs/decisions/0025-engrave.md)). |
| 2D Chamfer           | partial     | Tested on `ops_2d`'s chamfered rim, picked by its lower loop and by its upper, and a sharp rim a millimetre wide, each on the pocket cleared first. Picked edges, or every edge of picked faces, chamfered with a chamfer mill or V-bit: a sharp edge to the chamfer width asked, a chamfer the model has followed from its lower edge; tip offset, clearance (the tool lifted off the part's other faces), finishing overlap, preserve order; the side of the part found from the part; the chamfer asked is held by the checks as cut on purpose, and anything deeper is a gouge ([0024](docs/decisions/0024-chamfer-and-2d-adaptive.md)). |

## 3D roughing

| Feature          | Status      | Notes |
|------------------|-------------|-------|
| Adaptive Clearing | partial    | Width of cut, fine stepdown, levels at flats and on shallow slopes, minimum corner radius, closed pockets, slot clearing along each closed area's middle line, round it in a channel ([0052](docs/decisions/0052-open-an-area-along-its-middle.md)), order by area, stay-down level, clearance and lift, rest machining from earlier operations, shaft and holder ([0007](docs/decisions/0007-adaptive-clearing.md)). Even slabs, fine levels even up to a flat and to the level above; by area, each slab's level then its fine levels up the wall, area by area; a pass going round on the spot ends, a pass that takes no more than the tolerance gives up its start, and stock too narrow for the load is taken along it ([#1](https://github.com/dan335/camcraft/issues/1)); helixes the largest that fits, no smaller than half the tool less its corners, nor a quarter of the tool, a ramp along the area's middle where none fits ([0036](docs/decisions/0036-adaptive-levels-order-and-entries.md)); nothing narrower than the tool gone down into, but taken along from the side or left, and a flat and a peak a hair apart one level ([0060](docs/decisions/0060-going-down-only-where-it-is-worth-it.md)); a step with no way on halved before a pass ends, and a way along a strip following the room's edge whole ([0062](docs/decisions/0062-a-step-longer-than-the-room.md)); a slot down an area's middle is fed by its slope and comes down through the air at the ramp angle ([0063](docs/decisions/0063-a-slots-ramp-fed-by-its-slope.md)). A new one cuts as deep as its flutes allow, with a preset too, as narrow as takes its preset's full-width cut's cross-section, its fine stepdown on at that cut's depth, the preset's depth a lap of its slots and helixes ([0064](docs/decisions/0064-how-deep-and-how-wide-adaptive-cuts.md)), and no lap of a helix, slot or ramp taking more cross-section than a pass ([0072](docs/decisions/0072-an-entry-takes-no-more-than-a-pass.md)). Each step is steered by the width of its cut square to the way it goes, where it ends ([0073](docs/decisions/0073-steer-by-the-width-of-cut.md)). The stock at a level is held exactly, as it began less every move made in it, and each cut, start, link and way down is read from that ([0129](docs/decisions/0129-adaptive-clearing-on-the-exact-stock.md)). Links stay down across what is cleared wherever lifting would go further, round what stands by every corner in reach with no cap, kept off the stock, rise to a slab's fine levels at the feed, and a slab's level starts nearest where the tool is; by area, each area is come to where the tool last was in it. Every guard, cap and fallback is counted as it is hit, told in the run's log and noted where it changed the path (CC247), what is left is told with its place and the reason for each piece (CC248), a piece no thicker than the stock to leave told apart as the finish's, a level ended on a bound fails (CC115), and proof parts measure them ([0066](docs/decisions/0066-adaptive-clearing-without-hacks.md)). Its cutting moves can be fed from the cut, a thinner cut faster as far as brings its chip back to the load's, as a setting off to start, and the stretches of its ways across that are vouched in air at the machine's fastest feed, which a machine may limit (`fastest_feed`) ([0070](docs/decisions/0070-feed-from-the-cut.md)); always, a cutting move that takes more than the load along itself, as it is read when made, is fed slower, so it removes no more a minute than a pass at the load (0070, amended). |
| Pocket Clearing  | partial     | Levels cut from the middle out, climb or conventional, flat areas, the stock larger tools left on walls, helix, ramp or plunge in ([0008](docs/decisions/0008-pocket-clearing.md)). Its time grows with the part's triangles ([open questions](#open-questions)). |

## 3D finishing

| Feature           | Status      | Notes |
|-------------------|-------------|-------|
| Parallel          | partial     | Tested on `ops_3d` as a new one starts, with the dome avoided 1 mm each way and with no clearance, with only the pocket's floor machined, with the floor machined with 0.5 mm of its own and with the top avoided 2 mm down. Passes at any angle, steep ground left to rings round the walls, which take down the steps the passes would leave there ([0014](docs/decisions/0014-walls-for-every-finish-over-the-part.md)), the nearest next from either end, entered straight down with no ramp ([0034](docs/decisions/0034-entries-and-order-of-the-finishes-over-the-part.md)); surface groups ([0033](docs/decisions/0033-surface-groups.md)). Kept above its Bottom, the models' bottom where none is given, its leads too, as every finish laid over the part is, so it never goes below the foot of a model standing on the stock's bottom ([0104](docs/decisions/0104-nothing-below-the-stock-unasked.md)). |
| Scallop           | partial     | Tested on `ops_3d` as a new one starts, with the dome avoided 1 mm each way and with only the pocket's floor machined. Rings a constant distance apart along the surface, slopes, both directions and orders ([0009](docs/decisions/0009-scallop-distance-field.md)); climbing unless asked, as contour and the 3D spiral, since job format 5, each ring the way that puts the surface it makes, on a slope the slope's, on the climbing side, a ring both round a hollow and round a boss the way most of it climbs, its length over a top the stock leaves bare having no say, both ways unchanged and a file before format 5 that left the direction out still cutting both ways ([0096](docs/decisions/0096-scallop-climbs-unless-asked.md)); every slope cut by the passes themselves, walls included, each point on steep ground found by a level move at its height; rings laid anew round faces avoided, inside out measured from the inner edges, one straight seam, the field's own order ([0035](docs/decisions/0035-scallop-over-every-slope.md)); the tool's surface cut where the ground machined ends, so its rings run down to where the tool leaves the part from above, and up an upright wall above a face avoided from the wall's foot ([0037](docs/decisions/0037-scallop-to-where-the-tool-leaves-the-part.md)); where the rings meet that line at a slant, closed rings that blend from the last whole ring into it, so no ring there ends in arcs, and a ring under the last down a steep wall ramped onto along it ([0038](docs/decisions/0038-scallop-rings-blend-into-an-edge-at-a-slant.md)); a sharp rim a break between zones, inside out and outside in, the rings stopping where the tool starts rolling over its edge and starting again past it, each border a ring, so none climbs over the edge and back, where the zones close every ring, the ground cut as one where they cannot ([0039](docs/decisions/0039-scallop-zones-at-a-sharp-rim.md)); each region's rings round its outside cut before what is inside them and its rings round its holes after, from the boundary in, and the other way from the middle out, so the two families are not cut by turns ([0041](docs/decisions/0041-scallop-hole-rings-after-what-is-inside.md)); inside the last ring going in with no corner, rings round a spine midway between its sides, blended into it, out from it inside out and in to it outside in, where offsets came to points ([0040](docs/decisions/0040-scallop-spine-inside-the-last-smooth-ring.md)); a band's rings counted by their real spacing, each distance's gradient taken as unit across a ridge of the field ([0038](docs/decisions/0038-scallop-rings-blend-into-an-edge-at-a-slant.md), amended); entered straight down with no ramp ([0034](docs/decisions/0034-entries-and-order-of-the-finishes-over-the-part.md)); surface groups ([0033](docs/decisions/0033-surface-groups.md)). Its lines carry what the field knows and are asked nothing from above ([0042](docs/decisions/0042-a-view-of-the-part-along-the-surface.md)); its ground is the surface of places the tool's tip can be, built from exact drops and level moves, walls and the flank beside the part faces of it, cut at the Bottom, the rings down the flank the field's own and, outside in, those wholly down it cut first, from the top down, to the level cut at the Bottom, as the surface's build marks them ([0050](docs/decisions/0050-the-tool-surface-from-exact-crossings.md)); its field true at any corner where the update is causal ([0048](docs/decisions/0048-the-march-on-any-triangle.md)); prisms of its surface left out, and places where its ground ends found only to their search's bound, said (CC232, CC233). |
| 3D Spiral         | partial     | Tested on `ops_3d` as a new one starts, and held whole on a made-up dish (`fixtures/jobs/dish.camcraft`). One continuous spiral over the surface of places the tool's tip can be, with no link between its turns: the turns follow the edge of the area at the Bottom and the two borders of a flat between two rolling strips, as a bowl's rim, and change gradually between, harmonic on each ring-shaped band and with one peak and ovals round it on the floor, on the surface's vertices joined again until Delaunay; the surface sampled only as finely as it needs, a floor or a straight wall in squares up to half the tool's radius between nodes and an edge, a bend or a foot at the lattice's own pitch, the blend solved with a multigrid cycle and the turns found from its slope in one sweep, then fitted both ways to the spiral as measured a revolution back, at the last as laid on the part, a drop asking only the triangles that could hold the tool and a level move closing in mostly without drops ([0128](docs/decisions/0128-the-tools-surface-sampled-as-coarsely-as-it-allows.md)); the stepover a maximum of the turns and of the spiral as cut; from the middle out or the outside in, climbing or not round an inside wall, one way only, shown in the app as clockwise or counter-clockwise for the tool's spindle; no corner feeds, which take one side of the passes for the whole operation where its stock is on one side round a hollow and the other round a boss; every point laid again as a true tool position and kept out of the part; the area's boundary followed exactly where it crosses the part, at the foot of a wall too, and a tolerance past where the tool may stand, so a stock round the model with no margin beside upright sides is cut as with one; ground in separate pieces above the Bottom, as copies of a part on a sheet, a spiral for each, as it would be alone, the nearest next linked; a floor with two peaks, a false peak, a band neither ring nor disc, a turn not one loop refused saying where, what is inside the floor's last turn counted as its one peak, so that a round dish exactly centred is one spiral; with smoothing on, its moves fitted with arcs that join tangentially; sharp turns, a spiral wider than the stepover, pieces off it, going back round its middle and pieces broken said, each place off it or going back said where (CC227 to CC231); a surface with prisms left out, and searches stopped at their bound, said (CC232, CC233, CC235) ([0051](docs/decisions/0051-one-spiral-that-follows-the-edges.md)). |
| Grain finish      | partial     | Held whole on the made-up dish (`fixtures/jobs/grain.camcraft`). Lines along the stock's grain over the ground gentler than the split (22.5° to start), back and forth strip by strip, then a 3D spiral round each steeper ring, starting along the split's edge over the lines' ends ([0067](docs/decisions/0067-grain-finish.md)). Refuses where the stock gives no grain (CC113) and steep ground that is no ring (CC114). Offered in the app. |
| Contour           | partial     | Tested on `ops_3d` as a new one starts and with the dome avoided 1 mm each way. Waterline levels, ramped down the wall from level to level, finishing and spring passes off the walls (not yet on a held job), by depth or by area, slopes ([0010](docs/decisions/0010-contour-and-flat.md)); surface groups ([0033](docs/decisions/0033-surface-groups.md)). A new one keeps the tool outside the silhouette, so it goes round the block's outside walls down to Z0 as well as round the pocket. A ring at a floor where the tool touches the floor and an avoided face's clearance at once is kept, taking the roughing's half millimetre off the floor round the dome. |
| Flat              | partial     | Tested on `ops_3d` with the 6 mm flat end mill as a new one starts and with the dome avoided 1 mm each way. Each flat face cleared at its own height ([0010](docs/decisions/0010-contour-and-flat.md)); only the flats it machines, kept clear of faces avoided ([0033](docs/decisions/0033-surface-groups.md)); a new one comes straight down onto each ring, a ramp along the ring a choice ([0034](docs/decisions/0034-entries-and-order-of-the-finishes-over-the-part.md)). A STEP model's flats are the faces it says are level planes, so a dome's top is not one ([0044](docs/decisions/0044-exact-shapes-from-the-kernel.md)). Each ring takes what it cuts on the side asked, for the spindle's turn: from the outside in, the ring along the walls with the walls there, round an island the other way, between two walls along both; a ring mostly along open edges keeps the floor inside there ([0106](docs/decisions/0106-flat-rings-climb.md)). |
| Spiral            | partial     | Tested on `ops_3d` as a new one starts and with the dome avoided 1 mm each way; there a new one laps 0.345 mm apart about the part's middle, with rings round the walls. Centre, radii, slopes, both directions and orders ([0011](docs/decisions/0011-patterns-dropped-onto-the-part.md)); a new one both ways, from its outer radius in, the pieces the part cuts it into the nearest next from their nearer ends, entered straight down with no ramp ([0034](docs/decisions/0034-entries-and-order-of-the-finishes-over-the-part.md)); surface groups ([0033](docs/decisions/0033-surface-groups.md)). |
| Radial            | partial     | Centre, radii, angles, slopes; the nearest spoke next, each from its nearer end where they go both ways, entered straight down with no ramp ([0034](docs/decisions/0034-entries-and-order-of-the-finishes-over-the-part.md)). |
| Morphed Spiral    | partial     | Turns from the boundary's shape into its centre; a new one both ways, its pieces the nearest next from their nearer ends, entered straight down with no ramp ([0034](docs/decisions/0034-entries-and-order-of-the-finishes-over-the-part.md)). |
| Pencil            | partial     | Tested on `ops_3d` as a new one starts with a 12 mm ball, larger than its floor's fillets, and a 6 mm one, which fits them, at a 40° bitangency angle and with two stepovers. Where the tool touches the part twice, found on a grid of drops and each point found exactly across the line: every crease between sheets of where the tool rests that meet sharper than the bitangency angle, and every wall's foot where what is below faces the wall at that angle or more; the nearest line next, both ways, one way (the wall on the right) or the other; overthickness; stepovers, passes either side a stepover apart along the surface ([0028](docs/decisions/0028-pencil.md)). |
| Ramp              | partial     | Tested on `ops_3d` as a new one starts, at a 2 mm stepdown, at a 0.5° ramp angle and with the dome avoided 1 mm each way. Contour's rings gone down wall by wall: each wall from the level above its top ring along it, once round it there but on the first wall, down to each ring below on the part at every height between, a stepdown a lap round the longer ring and no steeper than the ramp angle, and once round its foot; the next wall the nearest; direction, flat areas, slopes ([0027](docs/decisions/0027-ramp.md)); surface groups, a wall's way down cut out where it touches only faces avoided ([0033](docs/decisions/0033-surface-groups.md)). A ring at a floor where the tool touches the floor and an avoided face's clearance at once is kept, as contour's is. A point of a lap that its new height puts in the part, and that no move across the lap clears, as in an inside corner, is raised until the tool clears it ([0118](docs/decisions/0118-step-through-solidcraft.md)). |
| Project           | partial     | Tested on `ops_3d` along the dome's foot, the floor's edge and the round's lower edge, as a new one starts, the other way, a millimetre up and with the 12 mm ball. Picked edges, open or closed, joined end to end, each seen from above and dropped onto the part where the tool rests, within the boundary, in the order picked; one way (closed clockwise, open as picked), the other way, or both ways (an open curve from its nearer end); each closed curve started nearest where the tool is; axial offset; slopes; lifted between curves ([0029](docs/decisions/0029-project.md)). Projecting other than straight down needs more than 3 axes. |
| Morph             | partial     | Tested on `ops_3d` between the dome's foot and the floor's edge, as a new one starts and one way, and between the R8 round's two edges. Passes between two picked curves, both open or both closed, each a step of the way from every point of the one to its match as far along the other, as many as keep each within the stepover of its match on the next, dropped onto the part within the boundary; two open curves matched end to end, the second turned round where it runs the other way; two closed ones clockwise, the second started where the matched points are closest; from the curve nearer the work zero; both ways, one way or the other way; slopes ([0030](docs/decisions/0030-morph.md)). |

## Drilling

| Feature                         | Status      | Notes |
|---------------------------------|-------------|-------|
| Holes picked by their rims      | done        | |
| Drilling to each hole's bottom  | done        | Tested on `ops_block`. A blind hole to its floor, a through hole through: down the cylinders below its rim where the model carries its exact surfaces, a hole in two halves as one, a drill point or countersink below not taken for its wall ([0044](docs/decisions/0044-exact-shapes-from-the-kernel.md)). |
| Peck drilling                   | done        | Pecks out of the hole at a depth given; or by each hole's depth (`peck_by_depth`, on in a new drilling in metal): in one go to 3 diameters, chip-breaking pecks staying in the hole to 5, out of the hole past that ([0083](docs/decisions/0083-metals.md), stage 7). Under stock standing over the rim, each hole is drilled from the stock's top, its R plane 2 mm over that and its pecks counted from it; held by `fixtures/jobs/notch-and-holes.camcraft`. |
| Through holes and spotting      | done        | A hole through drilled past its far face by the drill's point and a margin (`break_through`, 1 mm in a new drilling), a hole spotted to a width at its top (`spot`); the System library's spot drills ([0083](docs/decisions/0083-metals.md), stage 7). |
| Dwell at the bottom             | done        | A `G4` at each hole's bottom posted as moves, in the control's unit (Masso milliseconds), read back; `G82` with cycles. |
| Canned cycles in the program    | partial     | Posted when a profile asks; off in every built-in post until dry-run on a machine. A cycle is posted for a hole of the path only where it is exactly what the path does there, and the program is read back against the path's holes; a drilling that is not is posted as its moves ([0046](docs/decisions/0046-passes-that-know-what-they-are.md)). |

## Shared settings

What an operation's Tool, Geometry, Heights, Passes and Entry & travel tabs
hold, across operations; which setting is on which, and why
([0137](docs/decisions/0137-what-each-operation-tab-holds.md)). Every panel's fields are
in one column and one width, its sections set apart by a line
([0148](docs/decisions/0148-one-column-down-a-panel.md)).

| Feature                                | Status      | Notes |
|----------------------------------------|-------------|-------|
| Machining boundary and containment     | done        | Stock, bounding box, silhouette or selection; centre, inside or outside; offset. |
| Faces and edges picked on the model    | done        | Picks survive a model re-exported ([0002](docs/decisions/0002-feature-references.md)). |
| Heights                                | done        | Clearance, retract, top and bottom, from the stock, model or selection. |
| Levels (multiple depths)               | done        | |
| Each setting described once            | done        | What a setting left out is worked out to, in one place the run, the checks and the panels read (`Operation::resolve`), recorded for each strategy; and one declared entry a setting (`entries`) that the range checks, the formulas' table, the panels' words and docs/jobs.md's table of every setting are read from, and the help and the docs are held to ([0085](docs/decisions/0085-an-operation-resolved.md)). |
| Stock to leave, radial and axial       | done        | Negative included. |
| Smoothing                              | done        | Every strategy but drilling, bore, circular and thread ([0015](docs/decisions/0015-smoothing.md)). |
| Slowing down in corners                | done        | Every strategy but drilling, bore, circular, thread, engrave, adaptive clearing, 3D and 2D, and the 3D spiral ([0016](docs/decisions/0016-feed-optimisation.md)). |
| Shaft and holder                       | done        | Off, pull away, trim or fail ([0021](docs/decisions/0021-shank-and-holder.md)). |
| Expressions                            | done        | `tool_diameter * 0.4`: the tool's and the operation's values and the job's variables by name, and functions such as `Math.min`; on operations, stocks, models, a layout's parts and setups, a bare number in the job's unit ([jobs](docs/jobs.md#expressions), [0078](docs/decisions/0078-variables-and-the-jobs-unit.md)). In the app every number field works out arithmetic typed into it (`11+15/16`). |
| Variables                              | done        | `[variables]`, numbers and formulas read by name in any formula, worked out in the order they need, loops refused; the job's `unit` for bare numbers, changed with what every formula comes to kept (`Job::change_unit`: the old unit written in, checked before and after, which the app's unit chooser calls, [0089](docs/decisions/0089-one-field-for-every-input.md)). In the app the tree's first root, a table to edit in place, and a formula typed into any number field of a stock, model, part, setup or operation, kept in the field itself, with the names it may read listed as it is typed and a menu to make a variable from a field's value ([app](docs/app.md#variables), [jobs](docs/jobs.md#variables), [0078](docs/decisions/0078-variables-and-the-jobs-unit.md)). |
| Defaults for new operations            | done        | As expressions where they follow the tool ([0020](docs/decisions/0020-defaults.md)). |
| Tabs                                   | done        | The layout's (`[layout.tabs]`), left by every operation of every setup that holds it: bars square to each outline on the lowest stock left there (the block's bottom, a faced side turned over, the web between cuts from both sides) out to the next model or the stock's edge, evenly round each outline, round holes and windows where asked; the clearings go round them as round a clamp, the other operations but drilling ride over them, rectangular or triangular; CC259 reads what they hold in the stock the setup leaves, CC260 an outline too short for one ([0120](docs/decisions/0120-tabs-on-the-layout.md)). In the app on the layout's panel, and drawn in the view with the stock. Not yet: tabs placed by hand. |
| Rest machining                         | partial     | Adaptive and pocket clearing, from earlier operations. |
| Machine and avoid surfaces             | partial     | On every 3D finish: the model machined or avoided, and groups of picked faces, each machined or avoided with its own radial and axial offsets. The tool meets each group grown by its offsets and rests on whatever is highest; a pass is kept where it touches a face machined, cut out where it touches only faces avoided, machined where it touches both; a flat avoided gets no passes; links lift off faces avoided; CC111 fails a program inside an avoided face's clearance. A V-bit or chamfer mill keeps clear of faces avoided too, grown as three convex pieces ([0087](docs/decisions/0087-one-tool-described-once.md)). In the app, on an operation's Geometry tab, the model set to machine or avoid, and groups of picked faces each machined or avoided with their own radial and axial offsets, tinted in the view. Tested on `ops_3d` with Parallel, Scallop, Spiral, Contour, Ramp and Flat, eleven cases with groups ([0033](docs/decisions/0033-surface-groups.md)). |

## Linking and entries

| Feature                               | Status      | Notes |
|---------------------------------------|-------------|-------|
| Lift to and rapid clearance           | done        | Minimum or full ([0004](docs/decisions/0004-linking-and-entries.md)); with the minimum, from one separate part of the setup to another (the pieces of its shadow from above) never staying down and across at the retract height ([0006](docs/decisions/0006-2d-linking-and-arcs.md), 2026-12-03). |
| Staying down between passes           | done        | A stay-down distance for each strategy. Passes reordered the nearest next for Parallel, Spiral, Radial and Morphed Spiral, each taken from its nearer end where the operation cuts both ways ([0034](docs/decisions/0034-entries-and-order-of-the-finishes-over-the-part.md)); Scallop's rings in the field's own order ([0035](docs/decisions/0035-scallop-over-every-slope.md)). Beside a wall below where the tool rests from above, a link stays down where the tool along it keeps out of the part, asked exactly ([0045](docs/decisions/0045-a-gouge-check-on-the-part-itself.md)), so it may rise onto the part. A finish's link across and down goes across at the higher of its ends, no lower than where the cut ended ([0065](docs/decisions/0065-leads-off-the-part.md)). |
| Leads                                 | done        | Vertical and level arcs and a straight. A finish over the part, Contour and Ramp leave and enter each pass along an arc to the part's normal, sideways off a wall, upright where that has no room ([0065](docs/decisions/0065-leads-off-the-part.md)). |
| Ramps and helices                     | done        | Ramp angle, maximum depth per lap, helix size from the tool, never below half the tool less its corners, nor a quarter of the tool; adaptive ramps along an area's middle where no helix fits ([0036](docs/decisions/0036-adaptive-levels-order-and-entries.md)). The finishes over the part take none: they come straight down onto a pass. A new Flat starts without one ([0034](docs/decisions/0034-entries-and-order-of-the-finishes-over-the-part.md)). |
| Smooth transitions between passes     | partial     | Zigzag passes joined by a half turn; contour ramps down the wall ([0012](docs/decisions/0012-transitions-and-entries-defaults.md)). |

## Models

| Feature                               | Status      | Notes |
|---------------------------------------|-------------|-------|
| STEP                                  | done        | Pure Rust (SolidCraft's kernel, solidcore, Apache-2.0), in the file's units, each face measured against its surface and its edges and each import checked against the file ([0118](docs/decisions/0118-step-through-solidcraft.md)). Each face keeps the surface the file puts it on and each edge the curves it runs along, beside the shapes fitted to the triangles, read by the measures and the Round operation ([0044](docs/decisions/0044-exact-shapes-from-the-kernel.md), stage 1 of 3). |
| STL                                   | done        | Text or binary, every solid of the file, one written inside out turned the right way out. |
| Shapes made in the job                | done        | *Add box*, *Add cylinder*, *Add tube*, *Add cone*, *Add sphere*, *Add dome* and *Add wedge* in the app; `box = [x, y, z]` or `shape = { kind = ..., ... }` in the job file, with no file to read; a shape's round faces exact, as a STEP file's ([0102](docs/decisions/0102-shapes-a-job-makes.md)). |
| Position, rotation and scale          | done        | A layout's model's, so a model stands as each layout places it ([0091](docs/decisions/0091-layouts.md)). Face up… and Face down… turn a layout's model by a flat face clicked, where it stands ([0090](docs/decisions/0090-a-model-may-be-one-body-of-its-file.md)). A model's own rotation and scale, for a file drawn the wrong way up or at the wrong size, apply in every layout that uses it, a layout's added on top, set on the model's panel with quarter-turn buttons, or in the job file ([0099](docs/decisions/0099-how-a-model-reads-its-file.md)). A model's own origin, a point of its box or a corner picked on it, is the point a layout places and turns about; the model's panel sets it and turns the model by a face clicked, picks stay on the model, and a turn, move or scale shows in the view in the frame it is typed; held by `fixtures/jobs/model-origin-corner.camcraft` ([0117](docs/decisions/0117-a-models-origin.md)). |
| A STEP file of several parts          | done        | A model may be one body of its file (`body = n`), its piece of the whole file face for face; the app asks, as such a file is added, for one model or one for each part, and splits a whole-file model into its parts, carrying its face picks ([0090](docs/decisions/0090-a-model-may-be-one-body-of-its-file.md)). |
| Arcs from the model's round edges     | partial     | A STEP model's own circles and arcs, however few points they are drawn in, and an ellipse followed as itself within half the tolerance; an STL model's fitted to its points ([0044](docs/decisions/0044-exact-shapes-from-the-kernel.md)). |
| Fine tolerances on large curved parts | partial     | A face the kernel's planner stops short of the tolerance on is refused, saying the machining tolerance that reads it ([solidcraft#34645](https://github.com/tangency-labs/solidcraft/issues/34645)); `bowl_01`, 380 mm across, reads at 0.0025 mm since the kernel's release 0.71.0 ([0118](docs/decisions/0118-step-through-solidcraft.md)). A round whose edge stands a file's slop off it reads at the tolerance its edges allow. |
| A model's measures                    | done        | Its smallest inside corners between walls and at a wall's foot, round and sharp, its smallest hole and its deepest pocket, with their places, seen from above as its job turns it; read from a STEP model's exact faces, estimated from an STL's triangles; worked out when first asked for, logged by `job` and `post` and in the JSON report's `models` ([0100](docs/decisions/0100-a-models-measures.md)); shown on the app's model panel as the same lines, worked out off the window's thread the first time the panel shows and kept until the model, its rotation or its scale changes. |

## Setups and stock

| Feature                                | Status      | Notes |
|----------------------------------------|-------------|-------|
| Several setups a job                   | done        | |
| Work zero                              | done        | The model's, a point on the stock or model box, or picked; with an offset. A new setup's is the stock's front-left corner on its bottom, on the bed. |
| Work offset                            | done        | Each program says the work offset its setup is cut at on its machine ([0075](docs/decisions/0075-nc-programs.md)). |
| Box stock                              | done        | Around models with margins, or a fixed box placed against them. A new stock round its models starts 25 mm larger along X and Y on each side (1 in in a job in inches) and 2 mm over the top; a new fixed box is centred on the models along X and Y, its bottom level with theirs. |
| Fixtures on the setup                  | done        | A setup lists the clamps, screws, vises and jigs standing on the table, a box, a cylinder or one of the job's models at a transform of its own on the bed (a model file can be added as a fixture straight from the setup's Fixtures +), each with a clearance, in the job file, on the setup's Fixtures tab and in its Fixtures group in the tree, placed by numbers or by a click on the stock and drawn with their clearance. The moves between cuts go over or round them; adaptive clearing, pocket clearing, contour, ramp, flat, a 2D pocket and 2D adaptive plan their passes round them, the shank, holder and spindle nose included; every other operation leaves out what would come within a clearance, or a hole or feature it cannot cut whole, and CC249 notes what was left; CC117 fails a program that comes within one ([0080](docs/decisions/0080-fixtures.md)). Held by `fixtures/jobs/clamped.camcraft`, a strap clamp, a screw and a vise. A setup can say its stock is held down from below (vacuum, tape, glue or screws), which CC121 reads; CC261 warns of a fixture over stock cut away ([0123](docs/decisions/0123-workholding-checks.md)). Not yet: how high the machine can lift. |
| Sheets that arrange their models       | partial     | A sheet of a given size that lays its models out on itself by their true shape seen from above, holes and all, laid again whenever a model, the sheet or a setting changes, never stored; every arrangement checked exactly. Spacing, border, rotation (none, half turn, quarter turns or a step), the corner packing starts from, the axis it is used up along, the face models stand on; up to 1000 copies of a model and a grain of its own; models in other models' holes; a pick cuts every copy; CC109, CC110 and CC225 ([0031](docs/decisions/0031-arranged-sheets.md)). Models may stand up to a quarter of the spacing further apart than asked. |
| Stock material and grain               | done        | A stock's kind of material, its wood from a list of species or its density, and which way its grain runs, asked only of solid wood, in the job (`material`) and on its panel's Material card; the grain drawn on the stock's underside in the view. Every run in the app, and the command line with `--chips`, holds the chips to that kind's chart and notes walls cut against the grain (CC240) ([0061](docs/decisions/0061-what-the-stock-is-made-of.md)); reads how each finishing move meets the grain, on slopes as on walls, colours the toolpaths by it and gives each finish's length against it, conventional and climbing, and with *Use grain direction* on feeds a finish slower through its stretches against it, starts a wall's passes on long grain and cuts its weak outside corners first ([0097](docs/decisions/0097-cut-by-the-grain.md)), and turns a finish that cuts both ways so that it climbs where it cuts against the grain ([0107](docs/decisions/0107-a-finish-cut-both-ways-climbs-against-the-grain.md)). |
| Metal stock                            | partial     | Steel of four grades, wrought aluminium and brass as a stock's kind; their chips held to a window from published figures for the grade and the tool's material ([0083](docs/decisions/0083-metals.md), stage 1 of its stages 0 to 8). The machine's spindle and its checks (stage 2) and one file a tool (stage 6). Each move's power, torque and the bend of its tool from the metal's cutting force (stage 3), in the log, the JSON report, the readout and the analysis: torque over the spindle's (CC251), a bend past camcraft's limit, 0.025 mm roughing or the tolerance finishing, which waits on the owner (CC252), and a surface speed outside the metal's band, a drill's for a drill (CC253), noted. Paths and defaults for metal (stage 5): new operations entering by helix or ramp at the metal's angle, roughing leaving 0.2 mm and conventional where the machine asks, a 0.01 mm tolerance, stock left counted from 0.1 mm, a tool that cannot plunge failing a plunge into the stock (CC120), coolant the metal does not want noted (CC254), and finishing and spring passes on 2D profile and contour. Speeds and feeds from the material (stage 4): a preset says its material, a new operation takes its tool's for the stock's, and where there is none one is worked out, held to the spindle's range, half its torque, the tool's bend and the machine's fastest feed, checked against the MR-1's chart; the System library's tools for metal. Holes (stage 7): a drill's preset worked out by the revolution from the metal's drill figures and held to half the spindle's torque, pecks by depth, holes through drilled through, spotting and spot drills, a dwell posted as a pause in the control's unit. A held steel job (stage 8) is not started. Nothing camcraft writes has cut metal yet. |
| Orientation                            | partial     | The 24 square ways a part sits. |
| Layouts at places                      | done        | A layout holds its models and stocks; a setup holds layouts at places on the bed, each its own way up and position, the same one more than once; a setup turned over starts each place from what was cut at it; blocks apart are each cut whole, nearest next, a rapid at the clearance height between them, a 2D operation from each block's own top; held by `fixtures/jobs/two-layouts.camcraft` and `fixtures/jobs/four-places.camcraft` ([0091](docs/decisions/0091-layouts.md)). In the app a setup's Position tab lists its places (layout, way up, position, Add place, Duplicate, Remove), layouts are made, duplicated and removed, a model is put into several, and a model or a layout chosen is shown alone. A place's position takes no formula. A layout lays one model any number of times, each with its own transform, a pick on the model cut on each; Duplicate on a layout's model adds another clear of the rest, shown as *bowl (2)*; two that overlap seen from above are refused; a model off a sheet repeats in a row or a grid (`repeat`, *Copies across*, *Copies down*, *Gap*), held by `fixtures/jobs/repeated.camcraft` ([0114](docs/decisions/0114-a-model-in-a-layout-more-than-once.md)). |
| Group operations by tool               | partial     | A setup's switch, off by default (`group_by_tool`): its operations cut tool by tool where the order does not matter, each tool's in the order listed, an operation kept after any whose stock it reads or that may cut where it cuts, seen from above, and the order taken only where it changes tools fewer times; said in CC262, the tree listing them in the order cut ([0122](docs/decisions/0122-group-operations-by-tool.md)). Tested on `ops_2d` and `ops_3d`: the stock left is the order listed's. A grouped setup is run whole after any change in the app; the check for files in the way before posting names per-tool files in the order listed. |
| Locating a block turned over           | partial     | A setup turned over is lined up by the edges, as any setup is touched off, or on two dowel pins: the setup it starts from bores two holes through the block into the spoilboard on the line the block turns about, clear of every model, as far apart as fits, with one of its own tools down a helix; the pin from the common metric and inch sizes, a fit and a depth into the spoilboard; the holes an operation the job keeps, worked out each time the setup is laid out; the turned setup's X and Y zero where the pins put the block; no room or holes deeper than the flutes fail (CC122), a hole or pin under a fixture warns (CC263); drawn in the view ([0125](docs/decisions/0125-locating-a-block-turned-over.md)). One block at one place, turned end over end about X or Y; not yet cut on a machine. |

## Tools

| Feature                                 | Status      | Notes |
|-----------------------------------------|-------------|-------|
| Flat, ball and bullnose end mills       | done        | |
| V-bits and chamfer mills                | done        | Finishing only; refused for clearing. Kept clear of faces avoided, grown by the clearance as three convex pieces each dropped exactly; no stock to leave, nor on a group machined ([0087](docs/decisions/0087-one-tool-described-once.md), stage 1 of six). Held by `fixtures/jobs/v-bit-avoid.camcraft`. |
| Drills                                  | done        | |
| Shank, neck and holder                  | done        | Built-in ER, BT30 and ISO30 holders; two built-in spindles, a tool changer's body checked above each holder. |
| Speed and feed presets                  | done        | Surface speed and chip load shown beside them. A preset may say the material it is for, and a new operation takes the one for its stock's; in a metal the tool has none for, one is worked out from the metal, the tool and the machine's spindle ([0083](docs/decisions/0083-metals.md), stage 4). A tool may say its coating. |
| System library                          | done        | Twenty-three common inch router bits, 1/32" to 2", with presets per material, each but sign foam's saying its material; and seventy-one tools for metal, carbide end mills and bull noses, HSS drills, chamfer mills and HSS and carbide spot drills, metric and inch, whose presets are worked out in the job. |
| Tool library, in folders, with undo     | done        | Kept in the shared folder where one is chosen, which several computers can share; never written over a file changed since it was read. A job's copy of a library tool follows it in the app, every field, by an id the two share; a job made before ids is linked by name as it opens ([0077](docs/decisions/0077-jobs-follow-their-libraries.md)). A tool has no number: its machine does, and the library shows where each is loaded. The library, the tool picker and a machine's tool table are searched, filtered by type and size, and sorted by any column. *Replace tool* puts another tool in the operations of a job that use one, chosen by ticks, as one edit ([0132](docs/decisions/0132-tool-numbers-are-the-machines.md)). |
| Tool libraries imported from CSV        | done        | As tool makers publish them. |
| Thread mills                            | partial     | Single-profile: a tooth of its profile angle one pitch tall on a neck as narrow as its root; imported from a library's CSV with its pitch and profile. |
| Machines of one's own                   | done        | A machine library beside the tool library, each machine its post, tool holding, spindle and motion, named and edited there only, made from a name and a post processor, its settings started from common spindles and machines ([0136](docs/decisions/0136-machines-and-their-programs.md)); a job keeps a copy of each it is cut on, which follows it ([0055](docs/decisions/0055-a-library-of-machines.md), [0075](docs/decisions/0075-nc-programs.md), [0077](docs/decisions/0077-jobs-follow-their-libraries.md)). A machine has a tool table, the cutter it holds under each number, which numbers the tools of the jobs cut on it, filled from the tool library on its Tools tab ([0132](docs/decisions/0132-tool-numbers-are-the-machines.md)). A machine may give the fastest feed a program asks of it ([0070](docs/decisions/0070-feed-from-the-cut.md)), edited on its Motion tab. A machine may say what its spindle does, its slowest and fastest speed, its power and the speed it has all of it from, whether it reverses, the coolant it has and whether it roughs conventional, edited on its Spindle tab: a speed outside its range fails (CC118), a tool turning counter-clockwise on a spindle that cannot reverse fails (CC119), coolant it lacks is noted (CC250); a cut in a metal asking more torque than it has is noted (CC251). The System machines have the Langmuir MR-1 gantry mill with its maker's figures, and a benchtop mill and a machining centre to start from. New operations that clear rough conventional where it says `rough_conventional`. |

## Simulation and checks

| Feature                                  | Status      | Notes |
|------------------------------------------|-------------|-------|
| Stock removal                            | done        | Every program simulated against the stock ([simulation.md](docs/simulation.md)). |
| Gouge check                              | done        | Nothing is posted that cuts into the part: CC112 asks whether the cutter, shrunk by the tolerance, keeps out of the part itself along every move it feeds on, exactly, triangle by triangle, with no grid and nothing sampled, at any stock size; chamfers and threads cut into it as the job declares them; and what lays moves on the part asks the same question as it lays them ([0045](docs/decisions/0045-a-gouge-check-on-the-part-itself.md)). CC107, the stock on its grid, is a second opinion ([simulation.md](docs/simulation.md#what-each-check-can-see)). The note of stock left over (CC206) is read across as CC107 is, so the top of a steep wall is not counted as stock left on its face (2026-12-03). |
| Rapid, plunge and feed checks            | done        | CC101 to CC106, among the failures, which run CC101 to CC121; the warnings and notes run CC201 to CC266, and CC299 ([jobs.md](docs/jobs.md#checks)). Each finding says in whole sentences what is wrong, where and what to do, its lengths, places and feeds in the job's unit; the dock, the tree's marks and the Checks window count the same findings, an operation's own warnings with them. CC106 fails a program that comes to its first cut or leaves its last under the stock's top as it stood. CC111 fails a program inside an avoided face's clearance. CC256 warns of a program that goes below the stock's bottom where nothing in the job asks it to ([0104](docs/decisions/0104-nothing-below-the-stock-unasked.md)). CC257 warns of a later program of a setup zeroed on a top an earlier one cut away ([0108](docs/decisions/0108-the-stock-as-it-stands.md)). CC258 warns of stock left in a hole, slot or gap of the part narrower than every tool, and CC259 of tabs that hold less than half their height of stock ([0110](docs/decisions/0110-stock-in-openings-and-tabs-that-hold.md), [0120](docs/decisions/0120-tabs-on-the-layout.md)); CC260 of an outline too short for a tab. CC121 fails an operation that cuts a model loose with nothing to hold it, a note where the setup says its stock is held down from below (`held_from_below`), and CC261 warns of a fixture standing over stock an earlier setup cut away ([0123](docs/decisions/0123-workholding-checks.md)). |
| Shank, holder and spindle nose check     | done        | CC108; against a setup's fixtures, each kept its clearance away, CC117. |
| Playback                                 | done        | Simulate, one switch for the job: move by move, with the cut stock and the whole tool; the transport and the timeline in the dock across the window, and opened, what the tool does at the playhead; the path coloured by its chip, the speed reached or the depth of cut, and what the checks found marked on it ([0056](docs/decisions/0056-what-the-tool-did-in-the-app.md), [0093](docs/decisions/0093-what-is-shown.md)). The dock's *G-code* tab, which an NC program's **View G-code** opens, shows the setup's program as posted for the machine shown, read only: each line records the move it does, reading back checks it, a line clicked takes the playhead to its move and lights it in the view, the line being run lights and stays in sight as it plays, an operation selected scrolls to its first line, and a search box finds text; only the lines in sight are laid out ([0121](docs/decisions/0121-the-program-in-the-app.md), 2026-12-20). |
| Cut stock while setting up               | done        | Selecting an operation while simulating takes the playhead to its end, showing what it leaves; an edit keeps the simulation and what still stands ([0093](docs/decisions/0093-what-is-shown.md)). |
| Machining time                           | done        | On the machine the setup is generated for, as its planner would move it, where the job says how it moves; otherwise length over feed, rapids at an assumed 5000 mm/min ([0053](docs/decisions/0053-how-a-machine-moves.md), [0075](docs/decisions/0075-nc-programs.md)). The app edits how a machine moves in the machine library ([0077](docs/decisions/0077-jobs-follow-their-libraries.md)). |
| Chip thickness                           | partial     | The chip each tooth takes on every move, at the speed the machine reaches, from what of the tool the simulated stock holds, against a maker's window for the bit's diameter in what the stock is made of (hardwood assumed where it does not say); the run says the shares below, inside and above it and the largest, and notes rubbing where an operation clears stock (CC238), deep full-width cuts (CC239) and, where the stock gives its grain, walls cut conventional against it (CC240) ([0054](docs/decisions/0054-the-chip-a-tooth-takes.md), [0061](docs/decisions/0061-what-the-stock-is-made-of.md)). The app reads it on every run, shows it under the playhead, colours the path by it ([0056](docs/decisions/0056-what-the-tool-did-in-the-app.md)) and graphs it over time under the timeline in the dock ([0057](docs/decisions/0057-the-analyze-tab.md)), and measures from it whether each path makes sense, noting CC241 to CC246 ([0058](docs/decisions/0058-does-the-path-make-sense.md)); the command line when asked (`camcraft job --chips`). Not yet: a user's own window; power and force from the stock's density. |

## Posts and programs

| Feature                                  | Status      | Notes |
|------------------------------------------|-------------|-------|
| Masso                                    | done        | Millimetres or inches. |
| Centroid CNC12 for an Avid router        | done        | Millimetres or inches. |
| GRBL                                     | done        | A program holds one tool: it stops at `M0` for the tool at its start, and one file of a setup of two tools is refused, since GRBL takes no jog while stopped and nothing would zero the second tool; a GRBL machine starts with one file for each tool ([0111](docs/decisions/0111-one-file-a-tool-where-a-tool-cannot-be-zeroed.md)). The machine must be homed before a program is run (`G53 G0 Z0`). Not run on a control by camcraft's authors. |
| CutControl, a small gantry mill's own control | partial | `cutcontrol`, `cutcontrol-inch`: no tool change (a program of two tools is refused; write one file for each tool), helices as straight moves within 0.002 mm, no canned cycles, no length offset, `M8`/`M9`, no `M2` or `M30`, the program ending at the file's end. Not yet run on the machine: the program end, helices, comments, the extension and `G53 G0 Z0` are not confirmed. |
| A post of your own, in TOML              | done        | |
| Arcs and helices in the program          | done        | `G2`/`G3` in `G17`, `G18` and `G19`. |
| Every program read back before writing   | done        | Read as a controller would, and held to its path. |
| Resuming a program partway               | done        | *Resume from here…* on an operation in the tree or on the G-code tab at the playhead, and `camcraft job --from-operation` (`--from-move`), write a program that starts there, for the machine shown: every program's preamble, across at the top of travel and down at the plunge feed to the cut; inside a hole, a plunge, a ramp or a helix it goes back to where that began; then the full program line for line. Read back, and the way down checked against the stock the run left at that point and against the setup's fixtures; named for where it starts; where a file is written for each tool, the files to run after it named ([0124](docs/decisions/0124-resuming-a-program.md), 2026-12-20). |
| The work zero said in the program        | done        | Under the header, where the work zero is and on which offset, and where Z0 is against the bed and the stock's top in figures, with what to touch Z off on where it is on either, in every profile's own comments ([0101](docs/decisions/0101-the-program-says-its-work-zero.md)). Measured on the stock as it stands when the program starts: a program after others of its setup that cut the top Z0 is on says how to set Z on what is left, and CC257 warns of it ([0108](docs/decisions/0108-the-stock-as-it-stands.md)). |
| Several operations in one program        | done        | A machine's `files`: one per operation (what a file that does not say gets), one for the whole setup with the tool changes inside it (what a job made new in the app gets; only for a post that changes tools by `M6`), or one for each run of operations with one tool, in the setup's order (`per-tool`, for a machine whose tools are changed and zeroed by hand, what a GRBL or CutControl machine starts with). Between two operations the tool always goes straight up clear; the one program is read back as each operation's own is, and each operation's motion in it is held to its own program's ([0074](docs/decisions/0074-one-program-for-a-setup.md)). |
| NC programs                              | partial     | A job holds the machines it is cut on (`[[machine]]`, job format 9), each with its programs under it, one for each setup it cuts ([0136](docs/decisions/0136-machines-and-their-programs.md)): the machine's post writes them ([0081](docs/decisions/0081-the-post-is-the-machines.md)), and each says its work offset, folder, file name and operations; a setup generated once for each machine that cuts it; `camcraft job --post` writes each into its folder, removing the files of its own an earlier posting wrote that it no longer writes, and records a fingerprint of what decided its files and one of each operation written, so which changed is told after a reopen too, `--out` all into one folder, `--machine` one; every older format read into this one, each posting what it posted. In the app, the tree reads NC programs, machines, programs; each program is posted by itself, so one that fails stops no other, is called by its file, named after the job, and has a panel of its own; a new job is on the only machine of the library or asks for one, which is made there from a name and a post processor; its dot (current, out of date, not posted, not known while a model loads), worked out from the job as loaded, reading no file, posting that records what it wrote, posting by itself, and a setup generated for each machine ([0075](docs/decisions/0075-nc-programs.md)). A job records each file it writes (`posted_file`), so a program is current only where its files are still the ones it wrote (*Not on disk*, *Changed on disk*, looked at by the worker), a posting writes over and removes only the job's own files and asks (the app) or refuses without `--replace` (the command line) before any other, and posting by itself stops at one; awaiting the owner's word ([0112](docs/decisions/0112-a-job-knows-the-files-it-wrote.md)). What no machine changes worked out once and read anew for each, in the app and on the command line (0075, amended). A machine may number the job's tools as its changer keeps them (`tool_numbers`), edited in its panel; held whole on `fixtures/jobs/two-machines.camcraft` (0075, amended 2026-12-08). |

## App

| Feature                                  | Status      | Notes |
|------------------------------------------|-------------|-------|
| Jobs as documents, in tabs, with undo    | done        | ([0019](docs/decisions/0019-undo.md)). A start screen with the recent jobs and the folder each is in; a job that cannot be opened said once, in plain words chosen by why. |
| Tree of the job, models, layouts, setups and NC programs | done | Models as shapes only; Layouts, each with two groups, Stocks and Models, and Setups, each with two, Operations and Fixtures, a model laid in it with a panel of its own for where it stands (its transform, Face up and Face down, its copies and turns on a sheet); a setup's Models tab says which models it machines, its Fixtures tab holds its fixtures and its Position tab lists its places, each a layout, its way up and its position ([0091](docs/decisions/0091-layouts.md)). Sections under the Job, the tree's title; a picture for each kind of row; status in one column at the right, second-rank words right-aligned and giving way in a narrow tree, a row's + always shown ([0095](docs/decisions/0095-how-the-tree-is-drawn.md)). Status dot and machining time on each operation; each program under its machine, with a dot saying whether it is still what the job makes ([0075](docs/decisions/0075-nc-programs.md)). The Job first, its unit at its right; a click on the tree's empty space selects the job too. A + at the end of each row that can have something added, in place of the Add menu; the menu bar is File and Edit. Rows dragged to where they go, stocks and models between layouts, a layout onto a setup, operations and setups, layouts and models into order, Ctrl for a copy, each also in the row's menu with Shift+F10 opening it ([0094](docs/decisions/0094-tree-groups-and-drag-and-drop.md)). Several rows of one kind under one parent selected with Ctrl and Shift clicks, the panel the last clicked's with a line saying how many, and Delete (the key or the menu), Take out of layout, Duplicate and Turn off acting on them all as one step to undo; a drag still carries one row ([0116](docs/decisions/0116-several-rows-selected.md)). As tall as its rows need, up to a share of the column it is dragged to, and remembered. |
| Properties on tabs                       | done        | Help with a sketch on hover. Every input is one of `camcraft_ui::field`'s: a number field held to the range the job's checks hold its setting to, from one place, a select, a row of choices, a box to tick, a value that may be left out, each worked by keyboard and naming its setting ([0088](docs/decisions/0088-what-is-typed-is-taken-first.md), [0089](docs/decisions/0089-one-field-for-every-input.md)). |
| Picking in the view                      | done        | |
| Generating by itself                     | done        | As editing settles, keeping what still stands ([0013](docs/decisions/0013-generating-by-itself.md), [0017](docs/decisions/0017-what-a-run-keeps.md)), told by stage keys the session writes and stamps on each run, compared with the job as it is now, and planned by one session store the command line shares; a change to only what is read off a run (material, the machine's motion or spindle, the post) reads its last run again alone ([0086](docs/decisions/0086-a-run-is-kept-by-what-each-stage-is-made-from.md)). A changed feed keeps an operation's own paths ([0130](docs/decisions/0130-feeds-written-after-the-paths.md)). |
| View cube                                | done        | |
| Millimetres or inches                    | done        | Each job is shown and read in its own unit, chosen on its Job panel; changing it writes the old unit into its formulas so nothing moves. New jobs and the libraries take Settings' *Units for new jobs*. In a job in inches, what the app makes starts at round inch values, one table for both units in `job::starting` ([jobs](docs/jobs.md#what-new-things-start-at-in-inches), [0113](docs/decisions/0113-round-inch-starts.md)). |
| Themes                                   | partial     | Omarchy's, bundled or your own ([0018](docs/decisions/0018-themes.md)). |
| How a control says it is on             | done        | A row of choices is one track, the chosen piece filled with the accent; a ticked box filled; a lit button tinted and edged; on's words heavier and the strongest in every bundled theme, held by tests ([0098](docs/decisions/0098-how-a-control-says-it-is-on.md)). |
| What the view shows                      | partial     | The view shows the thing selected, or the last selected that has a shape, and a caption names it; nothing of a hidden setup is on screen or playing; a *go there* selects its operation; which machine's run a setup shows is chosen under the view. One Simulate switch for the job; the panel always the selection's; a dock across the window with the setup's state and the run's result, the transport, what is at the playhead and the analysis, its graphs on the timeline's axis; the view's Display panel, what is drawn and how for what it shows, a legend left in its corner when shut; generating shown as bars over the foot of the view, the dock kept still, and on the tree's rows ([0103](docs/decisions/0103-generating-over-the-view.md)). All five stages of [0093](docs/decisions/0093-what-is-shown.md); not yet selecting by a click in the view, nor the checks in the dock. |
| Shared folder                            | done        | One folder in Settings for the tool and machine libraries, the machines' post files, your own themes and the settings the same everywhere, so every computer that uses it has the same; a folder with a file uses it, one without gets this computer's, nothing is written over another computer's change, and one that cannot be reached leaves this computer's own in use; stopping takes the folder's home, and camcraft's files among others can be moved to a folder of their own in it ([0092](docs/decisions/0092-the-shared-folder.md)). |

## Project

| Feature                                  | Status      | Notes |
|------------------------------------------|-------------|-------|
| Windows and Linux builds                 | done        | On [Releases](https://github.com/dan335/camcraft/releases), no installer. |
| The same programs on any core count      | done        | A run works on the threads it is given; the determinism gate's tests each work on one thread and on eight and hold that they did, and golden tests hold the rail jig's, the sheet's, an `ops_3d` job's, a Morph's and a Project's along picked edges (`fixtures/jobs/picked-curves.camcraft`), `fixtures/jobs/passes.camcraft`'s, a made-up dish's 3D spiral's (`fixtures/jobs/dish.camcraft`), the grain finish's (`fixtures/jobs/grain.camcraft`), a contour's fed slower against the grain (`fixtures/jobs/grain-eased.camcraft`), a contour's and a profile's with their weak corners cut first (`fixtures/jobs/grain-walls.camcraft`), a scallop's and a parallel's cut both ways that climb against the grain (`fixtures/jobs/grain-both.camcraft`), slot clearing's (`fixtures/jobs/slotted.camcraft`), the lego brick cut from both sides (`fixtures/jobs/two-sides.camcraft`), the basic operations' block held by fixtures (`fixtures/jobs/clamped.camcraft`), a V-bit's Parallel round a face avoided (`fixtures/jobs/v-bit-avoid.camcraft`), one job posted for two machines (`fixtures/jobs/two-machines.camcraft`), five models in two layouts (`fixtures/jobs/two-layouts.camcraft`), one layout at four places turned over (`fixtures/jobs/four-places.camcraft`), a notch the tool's width and two holes, each under stock left standing (`fixtures/jobs/notch-and-holes.camcraft`) one model repeated three times in a row (`fixtures/jobs/repeated.camcraft`) and a model placed by a corner as its origin (`fixtures/jobs/model-origin-corner.camcraft`), whole programs, and what the tools met, to the SHA-256 recorded where one thread and eight agreed. Windows and Linux are recorded each on their own, their maths libraries rounding differently in the last bit; `scripts/golden-linux.ps1` runs Linux's in WSL ([0043](docs/decisions/0043-same-programs-on-any-core-count.md); the passes job, for tabs, corner feeds, the trims and ordering, [0046](docs/decisions/0046-passes-that-know-what-they-are.md)). |
| A saved job keeps its meaning            | partial     | A file means its format's defaults where it leaves a setting out: each format's, 1 to 5, are recorded, every setting of every strategy, and a test holds the code to the newest; an older format is read a step at a time, a newer one refused naming both; a saved job says which camcraft wrote it. |
| The command line for programs and agents | done        | `--json` on `job`, `post` and `compare`: what was found as one JSON document on standard output, every check, operation, program and error, built from typed structs in the session, its keys held by a test; `camcraft picture`: a setup drawn as a PNG in software, with no window and no graphics card, the stock coloured as the verifier judges it, the paths by what each move does, from above, a side, the corner or underneath, the same bytes on one thread as on eight ([0082](docs/decisions/0082-results-as-data-and-pictures-without-a-window.md), [docs/command-line.md](docs/command-line.md)). |
| An everyday run and a full run           | done        | `scripts/check.sh` leaves to the full run (`--all`, `scripts/check.ps1`) the tests that take ten seconds or more on their own, ignored as slow, the golden ones among them; the full run runs every ignored test but `scripts/by-hand.txt`'s measurements, and its determinism gate reads the test gate's results rather than building every crate again to run its tests a second time. The full run also runs the examples in the API documentation. For a change to what was then camcraft-core the everyday run took 375 to 477 s, from 1,205 to 1,221 s ([0068](docs/decisions/0068-an-everyday-run-and-a-full-run.md)). The tests that run every strategy's case dozens of times (`run::tests_views`, `store::tests_kept`) simulate their stock on the grid a large stock gets, but for the few cases a finer one is needed to show. Edits to a whole job are held on four small jobs on parts made for it (`store::tests_parts`, camcraft-geom's `parts`) and on the sheet; the eleven large jobs they stand in for are run by hand before a release. The app's tests open a small plate cut from both sides where they need no more, and a cutter's drops and moves are held to the exact answer at a tenth of the places, at all of them by hand when how they are worked out changes (CONTRIBUTING.md) ([0086](docs/decisions/0086-a-run-is-kept-by-what-each-stage-is-made-from.md)). |
| A build in minutes                       | done        | Dependencies are built without debug info and SolidCraft's four largest crates at opt-level 1: every test target from nothing in about 10 minutes, from over 38, a worktree's `target` about 11 GB, from 21 and more; the tests run as fast but STEP import's, 34 s from 23. Every crate depends on `crates/camcraft-workspace-hack`, kept by `cargo hakari`, so building any crates builds each dependency one way and SolidCraft's kernel once; the `hakari` gate holds it current ([0119](docs/decisions/0119-build-time.md)). An edit builds only what reads it: a build that is not a release build is named `+dev` and watches no file, and what the tests share in camcraft-job and camcraft-toolpath is always built, so one crate's tests and every crate's are the same build ([0134](docs/decisions/0134-builds-that-stay-built.md)). |
| Layers that depend one way               | done        | The code is in layers, each a crate using only those under it. What was one core is four, `camcraft-job`, `camcraft-toolpath`, `camcraft-strategy` and `camcraft-engine`, and the post sees the first two alone; the app's controls are `camcraft-ui`, on the job alone, and its 3D view `camcraft-view`, which sees no run. The `layers` gate (`scripts/layers.py`, `scripts/layers.txt`) holds every crate and module to its layer ([0133](docs/decisions/0133-layers-that-depend-one-way.md)). |
| What is kept between runs                | done        | Everything costly is kept by what it is made from: one keep (`camcraft_toolpath::keep`, bounded at 1 GiB), one world an operation asks everything of the part (`camcraft_engine::world`: the part with its faces grouped, and the exact questions drop, level and clear, whose answers have their own types), one row for each strategy (`StrategySpec::uses` and the run's recipe), and an operation worked out in stages kept by key: what it cuts, its paths, its passes, linked, each asked of the keep, so keeping an operation, linking it again and working it out are one mechanism; a test holds that no stage reads what its view of the operation leaves out, every strategy's program with each later setting set alone and all together the same bits as with every stage given everything, and another that a run with a keep makes the bits of one made afresh, each such setting handing back every stage before the one it first reaches. Order, smoothing and tabs redo from the passes; the heights between cuts and the retraction policy only link again, and so do the leads, the entry and the shank and holder clearances where the strategy's own paths do not read them, as its row says. The feeds, the spindle speed, a tool's flutes and how fast the machine moves redo from the passes too: a strategy's paths say how each move is fed and hold no number ([0127](docs/decisions/0127-everything-costly-is-kept-by-what-it-is-made-from.md), 2026-12-21; [0130](docs/decisions/0130-feeds-written-after-the-paths.md), 2026-12-24). |
| Where a run's time goes                  | done        | A run times its stages, its own and each operation's, down to its strategy's inner ones for the 3D Spiral, Adaptive, Scallop, Parallel, Pocket Clearing and Contour: each one's wall time and, where its work is spread over threads, their time summed. The command line logs the largest and its JSON report has them all (`setups[].timings`); `scripts/bench.sh` and `scripts/bench.ps1` run the bench set, three jobs on the 380 mm bowl with the dish and ops-3d jobs, on the release build, the measure of generation speed ([0126](docs/decisions/0126-a-run-times-its-stages.md), 2026-12-21). |

## Not planned

Turning, multi-axis (3+2, 4- and 5-axis), probing and additive.

## What the simulator cannot check

The simulator verifies against a *simulated* part. It cannot check the things that
actually break cutters on the day:

- **Only one machine is known to have run camcraft's programs.** The owner's
  machine has cut wood with them since 2026-12-01. No machine with another
  controller is known to have run one, so the Centroid, GRBL and CutControl
  posts are untried. The Masso profiles were built from the controller's documented
  G-code reference, the Centroid ones for an Avid router from the CNC12 post
  processor Avid publishes. Dry-run a post well above the work before it
  cuts on your machine. The tests read every program back as a controller
  would and hold it to its path (`camcraft_post::readback`), but nothing
  there knows what a machine's own macros do, such as Avid's tool change at
  `M6`. Canned drilling cycles are off in every built-in profile until they
  have been dry-run.
- Nothing knows whether the WCS is where the job assumes, whether the tool in the
  spindle matches its `diameter`, or whether the stock is the size the job was told.
- Cutting wood on one router says nothing about another
  machine, another controller, another material or an operation it has not
  cut.

## Open questions

- **Fine tolerances on large curved parts.** SolidCraft's kernel bounds the
  points its planner gives a face (tangency-labs/solidcraft#34645). A face it
  stops short of the tolerance on is refused, naming the machining tolerance
  that reads it. `bowl_01`, 380 mm across, reads at 0.0025 mm since release
  0.71.0
  ([decision 0118](docs/decisions/0118-step-through-solidcraft.md)).
- **Pocket clearing's time grows with the part's triangles.** Profiling the
  example job, its roughing took 5.7 s on 33,824 triangles and 41.3 s on 206,058,
  where finishing, which drop-cuts through a BVH, went from 0.67 s to 0.83 s.
  Something in clearing visits every triangle where an index would visit few. Not
  yet found; the ruled-face rebuild (decision 0001) hides most of it for now.
- **Triangles of no area.** SolidCraft's kernel gives a user's part about
  80,000 triangles with two corners at one point at 0.0127 mm, and none at
  0.0025; the weld drops them and the part stays closed
  ([decision 0118](docs/decisions/0118-step-through-solidcraft.md)).

## Standing cautions

- **`fixtures/step/` holds real shop jigs,** published with the repository by choice.
  Parts that cannot be published belong in `CAMCRAFT_FIXTURES`, never in a commit.
- **B-spline and revolved faces are held to their surfaces only as the kernel
  read them.** `step-check` holds faces on planes, cylinders, cones, spheres and tori to
  the surfaces in the file's text, but a B-spline, a surface of revolution or an
  extrusion only to its box. The importer measures every curved face's mesh against
  the kernel's surface for it, which sees a mesh too coarse but not a surface misread.
  `scripts/kernel-trial.sh` measures that against the true shape.
- **The public fixture set cannot reproduce the bug that disqualified
  `truck-stepio`.** The part that exposed it is private. A synthetic
  sculpted-surface fixture should replace it.
- **There is no CI yet**, so `scripts/check.sh` is the only
  thing between a mistake and `main`. Run it unpiped: piping through `tail` buffers
  the whole run and hides progress.
