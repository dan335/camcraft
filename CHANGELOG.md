# Changelog

What changed in each release, newest first. Each release's page
([Releases](https://github.com/dan335/dcpcam/releases)) has the downloads and
the same notes at more length.

## Unreleased

**camcraft is now called dcpcam.** Your `.camcraft` jobs open and save as
before, and *Save As* makes a `.dcpcam` file. The first time the app starts it
copies your tools, machines, themes and settings over, and leaves camcraft's own
where they are. If you use a shared folder, update all your computers together.
The command line is `dcpcam`, and its variables are `DCPCAM_TOOL_LIBRARY` and
`DCPCAM_MACHINE_LIBRARY`. In a posted program only the comment that names the
version changes.

**Panels are easier to read.** The fields of every section, and of every tab,
are in one column and one width. Sections are set apart by a line, notes are
smaller and sit under the setting they are about, and nothing touches the
panel's edges.

**See a program's G-code from the program.** Click a program under *NC programs*
and press **View G-code**, or right-click it in the tree. The G-code opens under
the view. Click a line to see the cut it makes. The tab it opens used to be
called *Program*, and is now *G-code*.

**An operation's settings are where you would look for them.** *Linking* is now
**Entry & travel**: how the tool gets into the stock, onto its passes and between
them. These moved:

- To *Tool*: ramp feed, retract feed, slowing down in corners, and shaft and
  holder.
- To *Passes*: reordering and reversing passes, beside the order and direction.
- To *Entry & travel*: entering closed pockets, and slot clearing.
- To *Geometry*: slopes, and a trace's sideways compensation.

**Plainer names.** *Optimal load* is *Width of cut*, *Multiple depths* is
*Levels*, *Machine cavities* is *Enter closed pockets*, *Flat areas* is *Levels
at flats*, *Shallow areas* is *Extra levels on shallow slopes*, *Feed
optimization* is *Slow down in corners*, *Retraction* is *Lift to* and *Safe
distance* is *Rapid clearance*, among others. The [job
guide](docs/jobs.md) lists every setting with its name and tab. Your saved jobs
open as they were and post the same G-code.

**Clearer messages on the start page.** While the shared folder is not
connected, one card says so, with a **Try again** button, and goes away once the
folder is back. You are told that it is back only if you changed something
meanwhile, and where that was saved. Other messages are cards that you can
dismiss, and no longer lines across the whole window.

**A stepped pocket is cut in steps.** 2D Pocket and 2D Adaptive Clearing cut
picked floors that touch each to its own height. They were all cut to the lowest
of them, and the program failed its check.

**Tabs stay whole.** A profile that went down a helix beside a tab could cut into
it, and nothing said so. No helix, ramp, lead or link cuts a tab now, and the
warning for a weak tab (CC259) reads the whole tab.

**No core left standing in a narrow place.** Pocket clearing, a 2D pocket and flat
finishing with a stepover wider than half the tool, as a new operation has, could
leave a strip standing down the middle of a narrow place. They cut it now.

**Ramp goes round walls.** On its way from a notch's floor to the ring round the
outside below it, Ramp went straight through the walls, and the program failed its
check. It also cuts the floor beside a wall that steps out over a ledge, which it
left up to a stepdown high.

**Whole floors in narrow channels.** Parallel, Spiral, Radial and Morphed Spiral
left a ridge along a channel narrower than twice the tool. Scallop left out pieces
of the floor in one little wider than the tool.

**STL files are read whole.** Only the first solid of a text STL holding several
was read, and nothing said so. A part written inside out is turned the right way
out.

**A quarter inch is a quarter inch.** `1/4in` typed into a length was taken as
0.0098 mm, because it divides by four inches. It is now refused, in a field and in
a formula, and says to write `1/4 * 1in`. In an inch job, `1in + 1/2` typed into a
field is now an inch and a half.

**Nothing is lost when a save fails.** A job that could not be saved says so over
the window, and stays open where you were closing it or quitting. Opening a job
that is open already goes to its tab.

**Settings that do nothing say so.** An operation given a setting it does not use
gets a warning that names it (CC266). A setup located on dowel pins warns of each
operation that cuts over a pin, and says how low the pins must stand (CC265).

**Less cutting air.** Pocket clearing no longer goes once round the outside of the
stock at every level, and operations go straight down beside the stock where they
went round a helix in air. Pocket clearing with a large ball or bull-nose tool is
also much quicker to work out.

Fixed in what is cut:

- Bore and Circular cut down through stock standing over their hole. They were fed
  straight down through all of it, and no check said so.
- The rapid down to a ramp stops above stock standing at the tool's very edge. It
  could run down beside it, and the job then failed CC106.
- A hole that starts the rapid clearance above the stock no longer fails CC202 over
  a rounding of a millionth of a millimetre.
- Two picked pocket floors that touch only at a corner are each cut to their own
  height. The higher one was cut down to the lower.
- A 2D Pocket or 2D Adaptive says how many of the picked floors the tool is too wide
  for (CC207). They were left with nothing said.
- Slopes that stop short of 90° no longer cut the part's upright outside walls.
  Contour, Ramp and Spiral went round them whatever slopes were asked.
- Scallop cuts the floor of a channel little wider than the tool to its ends, where
  it left rings out.
- An operation that would take more than 10,000 levels is refused. Pocket Clearing and
  Contour stopped short of their bottom, and 2D cuts and Facing cut in deeper steps
  than asked, without a word.
- Facing, and any pass that starts where the tool only touches the stock's side, goes
  straight down beside the stock. It went down a ramp or a helix in air.
- Pocket Clearing of stock no larger than the part no longer goes round the part's
  corners in air at every level.
- In a program in inches, a small arc could be written in a way a GRBL control
  refuses (error 33) and stops at. Programs in inches you posted before show as
  out of date once. Another program in inches could be refused as not reading back
  to its path.
- A program that writes only some of a setup's operations showed as up to date
  after a later operation was changed that moved it.
- The rings a Spiral or Morphed Spiral cuts round steep walls go the way its
  direction asks. They always climbed.
- 2D Chamfer is as wide at the ends of an open edge as between them, stops where
  the tool runs out of room at a wall and says so (CC221), and no longer leads in
  below a pass its clearance lifts.
- 3D Spiral and Grain finish cut a strip of their area, or a neck between two wider
  places, that is barely wider than the tool. It could be left out with nothing said.
- Engrave runs smoothly from a straight side onto a round end.
- A thread's lead-in stays inside the hole, and a 2D lead onto a ring hardly wider
  than the tool no longer goes past it into the wall.
- The warning of stock left in openings too narrow for the tool (CC258) no longer
  counts all the waste round the parts on a large sheet cut with a very small bit.
- A tapered tool with a flat tip no longer fails its job by a thousandth of a
  millimetre on an edge.
- An operation with a negative stock to leave no longer fails for a rapid move
  beside a side it was asked to cut past (CC102).
- A face, bore, circular, slot and trace may leave negative stock on the floor
  deeper than a bull-nose's corner radius, as other 2D operations may.
- A shaft or holder clearance, or a shortest ring, below zero is refused. So is a
  Flat with direction `both-ways` in the job file, which was cut as climb.
- `dcpcam job --post` and `--out` write nothing when a chosen setup fails its
  checks, also when no machine cuts that setup.
- A job saved by an older version whose finishing passes or tabs had formulas
  opens as it cut.

Fixed in the app:

- What you typed for one machine or tool could go to another clicked straight
  after.
- The floor's stock to leave followed the wall's over its own formula.
- Opening Entry & travel, or Passes, could change the job.
- Deleting a group of faces, or taking a layout out of a setup, moved later
  formulas to the wrong one. Putting a group of settings back to its default left
  its formulas behind.
- A model renamed while it loaded never finished loading, and Browse on a model's
  own file, exported again, did not read it again.
- A sheet made a box, or a model taken off a sheet, left a job that would not run.
  So did duplicating or moving the operation that bores a setup's pin holes.
- Checks said "No problems found." of a run that was stopped or out of date, and
  the red dot of a setup cut on two machines could open the wrong machine's checks.
- With Group by tool, the wrong operation was marked as failed or waiting.
- Hiding an operation's toolpaths stays with that operation when the order changes.
- Searching the G-code while it is made again said "Not found".
- Uneven scales are shown as three numbers after an undo.
- A change to the shared preferences that could not be written is written later.
- Enter on a variable's whole name put in a longer one.
- A very large scene ended the app, and a folder with a comma in its name did not
  open on Windows.

## 0.29.0 — 2026-12-30

**NC programs, then machines, then programs.** *NC programs* in the tree now
holds the machines you cut on, and each machine holds its programs. A program is
one setup cut on that machine. A job can have several machines, each with several
setups, and the same setup can be cut on two machines. The + on a machine adds a
setup to it.

**Each program is posted by itself.** Post, Show in folder and the status dot are
on each program. One that isn't ready no longer stops the others. **Post all**
posts every one. Click a program to set its work offset, folder, file name and
operations.

**Files are named after the job.** A new program's file starts with the job's
name, such as `bowl-Setup-1.nc`, so two jobs in one folder no longer want the same
file. The tree shows that name. File names in jobs you already have stay as they
are.

**A job starts on your machine, or asks for one.** A new job is on your machine if
your machine library has just one. Otherwise the tree says **Choose a machine…**.
Until you choose, you can design and simulate, but not post. New jobs no longer
start on a blank *My machine* that posted for Masso.

**Making a machine is quick.** **New machine…** asks for a name and a post
processor. You can fill in the rest later, or never. Without a tool changer you
can leave the tool table empty: tools are numbered 1, 2, 3, and a controller that
can't change tools, such as GRBL, gets one file for each tool.

**No more System machines.** Instead, *Tool holding*, *Spindle* and *Motion* on
your own machine each have **Start from…**, which copies in the settings of a
common spindle or machine for you to change. Jobs that used a System machine keep
their copy of it.

**A machine is named in one place.** Rename it in the machine library and your
jobs follow. It can't be renamed in a job. A machine no longer has
*Description* or *Takes tools in*: neither changed anything that was cut or
checked.

**Your machine's bits come first.** *Select tool* opens on the tools loaded in
the machine you're cutting on, by T number, when the operation can use one of
them. Your job's tools and the tool library are below. This needs a tool table on
the machine.

**The shared folder is clearer.** Settings says which files camcraft keeps in it,
and **Show in folder** opens it. **Stop sharing…** gives this computer its own
copy of your tools and machines as they are now; before, going back brought up
old ones. If the folder has other files in it, **Move to a folder of its own…**
puts camcraft's files in a `camcraft` folder inside it. Your other computers find
it by themselves once they have this version, so update them first.

**Your saved jobs open as they were** and post the same G-code. Programs you posted
before show *Out of date* once: post them again to clear it. This is job format 9,
so older versions of camcraft can't open a job saved by this one. On the command
line, `--machine` replaces `--output`, and each entry of `programs` in the JSON
report is one program, with `setup` in place of `setups`.

## 0.28.0 — 2026-12-29

**Tools are easier to find.** The tool library, *Select tool* and a machine's
tool table now list tools the same way. Each row shows the shape of the cutter,
its name and its description.

- **Search** looks at a tool's name, description, maker, type, size, folder and
  presets. Type several words to narrow it down, such as `upcut 1/4 hardwood`.
  A size such as `1/4` or `6mm` finds cutters of that diameter.
- **Filter** by type and by size with the buttons under the search. The folders
  show how many matching tools each one has.
- **Sort** by any column: click its header, and click again to reverse it. Lists
  start sorted by type and then size, with the tools loaded in the machine first
  in *Select tool*.
- **Use the keyboard**: *Select tool* opens ready to type. Up and Down move
  through the list and Enter uses the tool. Double-clicking a tool uses it too.
- *Select tool* hides the tools the operation can't use, says how many, and
  shows them again when you untick the box.

Escape in a search field now brings back the whole list; it used to empty the
field and leave the list as it was.

**For programs built on camcraft's crates:** `camcraft-core` is four crates.
`camcraft-job` is what a job file names (`camcraft_core::job` and `say`),
`camcraft-toolpath` the cutter, the path and its load, `camcraft-strategy` the
patterns (`camcraft_core::strategy`), and `camcraft-engine` the setups and the
run. Depend on those you use; nothing keeps the old name. The app, the command
line and every posted program are as they were.

A build of camcraft that is not a release build names itself `0.28.0+dev` in
the programs it posts and the jobs it saves, not by its commit. The downloads
are release builds and name theirs as before.

## 0.27.0 — 2026-12-26

**Tool numbers belong to the machine.** A tool in the tool library no longer
has a T number. A machine has a tool table instead: the cutter it holds under
each number. A job's tool is posted under the number its machine has it loaded
as, and copies of one cutter, kept in several folders with presets of their
own, share it. A tool the table does not have is given the next number above
the highest one, and keeps it. *Renumber* is gone, and so are the System
library's numbers.

**Fill in the table once for each machine.** Open **Machines**, choose your
machine and its **Tools** tab, press **Add tool…** for each tool you keep in
the machine, and type the number the machine has it under. Typing a number
another tool has swaps the two. The tool library then shows where a tool is
loaded. You can leave the table empty: each job then numbers its own tools
from 1, in the order they are used.

Your tool library opens as it is, without its numbers, and jobs open with the
numbers typed for their machines kept. The other numbers are not carried over,
so **check the T numbers of a job's programs against the machine before you run
them again**. Jobs saved now are format 7, which 0.26.0 cannot open. Nor can it
read a machine library once a machine in it has a tool table, so update every
computer that uses a shared folder.

**Every program lists its tools at the top**, each with its number, under the
name it uses again where it changes to it. A tool with no description is now
called by its name in the job, where the program said nothing.

**A warning where a tool is not as the machine has it loaded** (CC264), for
example "T3 is the 1/4 upcut on My router. This job uses T3 for the 1/4
downcut: load it before running."

**An NC program lists its tools**, in place of its tool numbers: each with the
operations that use it and whether the machine has it loaded. You can type
another number for a job there. That never changes the machine.

**Replace tool…** puts another tool in every operation of a job that uses the
old one, or only those you tick. It is on an NC program's list of tools and on
an operation's Tool tab. Before anything changes, it shows how the two tools
differ, which operations the new one cannot cut, where each operation's speeds
and feeds come from, and the number the tool gets. The values you set yourself
are kept. One undo takes it all back. Where the machine now has another tool
under a number the job uses, the list offers that tool.

The JSON report says where each tool's number came from (`number_from`). An NC
program posted before reads as out of date until it is posted again. The
toolpaths in it are the same.

## 0.26.0 — 2026-12-26

**Generating again after a small change does less work.** Changing how an
operation is ordered or smoothed, or a layout's tabs, no longer works its
toolpaths out again: they are kept, and only what comes after them is
redone. Adaptive clearing is the exception for smoothing: its toolpaths keep
clear of the stock by as much as smoothing may move them, so they are worked
out again. Changing a feed, a spindle speed, a tool's flutes or how fast the
machine moves keeps the toolpaths too, whatever the operation, but in a setup
cut tool by tool: only the feeds are written anew. The cut simulation is kept
as well, for that operation and those after it, wherever the tool goes
exactly where it went, and so is how it meets the grain: a new feed for the
3D Spiral of a 380 mm bowl is ready in about two seconds. A changed number of
flutes simulates that operation again. Generating one operation alone no
longer simulates the others again where the stock they cut is the same. A
later setup that starts from the one changed is kept as it was cut, unless
the changed operation is smoothed or uses the grain direction, as its feeds
may then move its cuts a little.
Changing how the tool goes between cuts (the clearance and retract
heights, or the retraction policy) only links the operation again, and so
does changing its leads, how it enters the stock (entry, helix diameter,
ramp angle and ramp stepdown) or the shank and holder clearances, where its
own toolpaths do not use them: a pocket, profile, bore, circular or thread
still works its toolpaths out again for a changed lead, as adaptive, a
profile, contour, ramp and slot do for a changed entry, and pocket clearing
and adaptive for a changed clearance. Undoing a change keeps the operations
as they were cut before it, rather than linking them again. Two operations
that use the same tool on the same faces now share the work of reading the
part. The app keeps this work in up to 1 GB of memory and lets the oldest
go first. The JSON report says of an operation whose toolpaths were kept
and whose passes were worked out again that it was `replanned`, and of one
whose passes were kept that it was `relinked`. No program changes.

**Checking a job takes less time.** The check that the tool stays out of the
model, and out of the stock an operation is to leave, now spreads the moves
that do go in over the processor's cores, where a run of them used to wait
for one. Reading how the tool meets the grain, which an operation that uses
the grain direction does, is quicker too. No program changes.

**The 3D Spiral works out many times faster.** On a 380 mm bowl with a
6 mm ball at a 0.6 mm stepover it took over twelve minutes to work out and
now takes 15 to 30 seconds, in less memory. The surface the spiral is
laid on used to be sampled a third of a stepover apart everywhere. It is
now sampled that finely only where the part needs it (along edges, bends
and the feet of walls) and coarsely over smooth ground, and the turns are
found in one pass and then fitted to the spiral as measured. Every point
cut is still placed on the part exactly and every move still passes the
same checks. A Grain finish's steep rings, which are 3D Spirals, are
faster the same way.

**Placing a tool on the part and cutting the stock take less work.** To
rest a tool on the part, only the triangles that could hold it are now
looked at, and moves that cut the stock one after another are cut together
on every thread where nothing needs to see the stock between them. This
helps any operation that uses them, the 3D Spiral most. No program
changes.

**The 3D Spiral's stepover is held on the path it cuts.** The distance
between turns used to be measured on the spiral before it was placed on the
part, which can move it a little. It is now measured on the path as cut,
and turns are added where they are too far apart. The warning for turns
further apart than the stepover (CC228) is measured the same way, so it can
now appear on a job that did not have it, and it says whether a smaller
stepover would help. Where the tool cannot follow the surface evenly, as at
the bottom of a slot hardly wider than the tool, it would not.

The 3D Spiral's programs change, and so does a Grain finish's where it has
steep rings: the turns lie in slightly different places and their number
can differ by one or two. A large part at a fine stepover is no longer
sampled more coarsely as soon (CC210), as the memory limit now counts the
samples made. CC234 is no longer raised, as the search it reported is gone. A spiral
whose turns, fitted, would be more than a band can hold is refused, saying
which band.

**Adaptive clearing works from the exact stock.** While it works out a
level, adaptive clearing now keeps the stock as it began and every move made
since, and reads each cut from that. It used to redraw the outline of what is
left after every pass, which was most of its work and moved the outline a
little each time. Working a path out is quicker for it: the roughing of a
380 mm bowl takes about 13 seconds where it took 26 to 37. What changes in the
toolpath:

- One cut that took 1.9 times the load limit is gone. On the eleven jobs it was
  measured on, no cut was found over the limit. The scorecard still counts one,
  by 8 %, where it counted two before; measured more closely, that cut is just
  within the limit.
- A lifted tool comes down only where no stock stands under it. Before, it
  could come straight down into stock it had stepped into.
- A pass starts where the tool touches the stock and ends with its last cut.
- The tool finds its way between passes along the paths it has already cut.

Both adaptive clearings' programs change, 2D too. Over the eleven jobs
the machine time is the same on average, from 4 % shorter to 4.5 % longer.
The longest is a level with many posts close together. In a sharp corner a
thin crescent of stock can now be left where cutting it would go over the
limit. With feed from the cut on, a way across that passes close round stock
is now fed as a cut, not at the fastest feed, when smoothing is on and the
stay-down clearance is 0.

**Adaptive clearing says why it left each piece.** The note about stock it
could reach and left (CC248) gave one reason for a whole level. It now gives
each reason with how much was left for it: no pass along it took any, taking
it would go over the load limit, or no room was found to go down to it. How
wide a piece is, is now measured to the job's tolerance. How much is left is
now all that stands there. Before, the note left out half the tolerance along
every edge, which made a narrow piece look far smaller than it was. A piece too
small for one decimal is told as small as it is, 0.04 mm², where the note said
0.0 mm² was left. The note on where it used a fallback (CC247) no longer names a pass
that ended over a film of stock too thin to be worth cutting: that is an
ordinary way for a pass to end.

**See where a run's time goes.** Every run now times its stages: laying
the setup out, building the stock, each operation's planning, linking and
cutting into the stock, and the checks, and within an operation the
strategy's own steps, such as the 3D Spiral's surface, solves and turns or
the Adaptive's slabs and steering. The command line's log gives a line for
the run and one for each operation with its four largest stages, and its
JSON report has them all under `timings`. Timing changes no program.

**A bench set for generation speed.** `scripts/bench.sh` (or
`scripts\bench.ps1` on Windows) builds the release command line, runs
three jobs on the 380 mm bowl and the dish and ops-3d jobs, and prints
each job's time and peak memory, and each operation's largest stages.

**Adaptive clearing works out about a tenth faster.** The app and the
command line now use a faster memory allocator. A run can take 100 to
200 MB more memory at its peak. No program changes.

**Simulate can be pressed only when it does something.** With nothing
generated for the setup shown, or a model or a layout shown, switching
Simulate on changed nothing in the view. The switch is now greyed out
then, and M and Space don't switch it on either. Once on, it can always
be switched off.

**Tabs can be hidden in the view.** The Display panel has a *tabs* box,
shown where the layout has tabs. Tabs used to be drawn only with the
stock's outline; now they have their own box, on at first, so the stock
can be shown without them.

**The Tabs section is shorter.** The note under it on how tabs are
placed and cut round is gone.

**Turn a block over onto dowel pins.** A setup that turns the block over
can now be lined up on two dowel pins instead of by its edges: choose
*Dowel pins* under *Locate by* on its Position tab. The setup it starts
from then bores two holes through the block and into the spoilboard, on
the line the block turns about, clear of every model and as far apart as
they fit. Put a pin in each, turn the block over onto them, and touch off
only Z: the turned setup's X and Y zero follow the pins. Its work zero card
and its programs' headers say so: set the block on the pins, keep the X and
Y zero the first setup left (copied from G54 to G55 where the two setups
use different work offsets), and touch off only Z. The first setup's card
and programs say to leave the spoilboard in place until the turned setup is
cut, as the holes go into it. Pick the pin from
the common sizes (6, 8 and 10 mm, 1/4, 5/16 and 3/8 in); the fit and how
far the holes go into the spoilboard have defaults. The holes are an
operation camcraft adds and keeps up to date, bored with one of the
setup's own tools; the view draws the pins and the line. CC122 fails when
there is no room for the holes or they are deeper than the tool's flutes,
and CC263 warns when a hole or a pin would meet a fixture. In the job
file it is `[setup.locate]` with `by = "pins"`. Setups located by the
edges, as every setup was before, are unchanged, and no program changes.

**A part cut loose with nothing to hold it fails.** A cut that frees a
model from the stock, with no tab, no web of stock and no fixture left to
hold it, now fails the program with CC121, naming the operation and the
model, as a loose part can be caught and thrown by the tool. This holds even
when it is freed only by the last pass, as the tool still cuts beside it.
If the stock is held down from below, by a vacuum table, tape, glue or
screws, turn on *Held from below* on the setup's Fixtures tab
(`held_from_below = true` in the job file): the same is then a note. A new
warning, CC261, says when a clamp stands where an earlier setup cut the
stock away, so that it presses on nothing or on a thin web. No program
changes.

**Resume a program partway.** When a job stops partway (a broken cutter,
a power cut, a stop to clear chips), camcraft can now write a program that
starts where it stopped. Choose *Resume from here…* in an operation's menu
in the tree to start at that operation, or on the Program tab to start at
the move under the playhead. The program starts as every program does,
with the units, the work offset, the tool and its length offset, the
spindle and the coolant. It then raises the tool to the top of its travel,
goes across to above where the cut resumes, and feeds down to the cut at
the plunge feed. Started inside a hole, a plunge, a ramp or a helix, it
goes back to where that began, so the tool never plunges where the path
ramped. After that it is the full program, line for line. It is read
back, and checked against the stock as the setup leaves it at that point
and against the setup's fixtures. It is named for where it starts
(`top-from-02-418.nc`). Where a program is written for each tool, it says
which files to run after it. On the command
line, `camcraft job --post --setup <name> --from-operation <n or name>
[--from-move <n>]` writes it, and the JSON report has a new `resumed` key.
No program changes.

**Group operations by tool.** A setup has a new switch, *Group by tool*,
off by default (`group_by_tool` in the job file). On, its operations are
cut tool by tool where the order does not matter, so a tool that comes
back later in the list is changed to once. Each tool's operations keep the
order they are listed in, and an operation stays after any whose stock it
reads (rest machining) or that may cut in the same place, so a finish never
runs before the roughing of its ground, a drilling never moves past a
clearing over its holes, and nothing is cut after the cut that frees its
part. The run says what it moved in a note (CC262), and the tree lists the
operations in the order they are cut. Off, no program changes.

**The program, in the app and linked to the path.** The dock opened has a
*Program* tab beside *Over time*: the setup's program exactly as posting
writes it for the machine shown, read only. Click a line and the playhead
goes to the move it does, which lights in the view; as the cut plays, the
line being run lights and stays in sight; select an operation in the tree
and the tab goes to its first line; a search box finds text in it. Every
posted line now records which move of which operation it comes from, and
reading the program back checks that record, so what the tab links is
what the machine does. No program changes.

**Tabs are drawn in the view.** A layout's tabs were set and cut but not
drawn, so nothing showed where they would stand. The view now draws each
tab's edges in the stock's grey, with the stock, in every setup holding
the layout and with the layout shown alone. No program changes.

**A selected model is tinted, not outlined.** A model selected in the tree
or in a layout had every edge drawn in orange, which read as a fault in
the model. Its faces are now tinted in the selection's amber instead, as
a model under the pointer already was in the hover's.

**Tabs are the layout's, and every operation leaves them.** Tabs were a
profile's setting, and an adaptive clearing or a pocket cut before the
profile could cut away the stock they were to stand in, leaving nothing to
hold the part. Tabs are now set on the layout, under *Tabs* in its panel
(`[layout.tabs]` in the job file), and every operation of every setup that
holds it leaves them: the clearings go round them as they go round a
clamp, and the other operations, drilling apart, ride over them. A tab is
now a bar square to the model's outline, standing on the lowest stock left
where it is (the block's bottom, or the web left between cuts from both
sides of a block turned over) up to its height, and out until it meets
another model or the stock's edge, so a cut going under the stock's bottom
no longer cuts it away. Tabs round holes and
windows are optional. CC259 now reads the tabs in the stock the setup
leaves, and the new CC260 says when an outline is too short for one. Job
files move to format 6: a profile's tabs move to the layouts its setup
holds, an inside profile's with tabs round holes and windows, and the job
says so when opened. Programs with tabs change: of the held programs, three
profiles' are recorded anew, and nothing else moves.

**Building camcraft takes minutes.** A build from nothing took over half an
hour, most of it SolidCraft's kernel, and a build folder passed 20 GB. With
debug info left out of the dependencies, and the kernel's largest crates
less optimised in development builds, it takes about ten minutes and 11 GB.
Building one crate, or the gates building the crates a change touches, no
longer builds the kernel again: a new crate, `camcraft-workspace-hack`, kept
by `cargo hakari`, has every crate ask for the same features of what they
share. The gates need `cargo install cargo-hakari --locked`. Release builds
and programs do not change.

**STEP files are read by SolidCraft's kernel.** camcraft read STEP files
with ogeom, which could take no more fixes under a licence camcraft can
ship, and which refused some real parts outright. They are now read and
meshed by SolidCraft's kernel, solidcore, at its release 0.71.0. Parts that ogeom refused now
read, and every part that read before still reads with the same faces, so
saved picks still find what they picked. camcraft still measures every
face against the file for itself, and now also holds each face to its
edges: a face filled straight across a notch is refused. A solid whose
triangles do not close, with a hole a tool could drop through however small,
is refused, naming the face. Where the kernel cannot mesh a face as finely
as the tolerance asks, the message says so and names the machining
tolerance that reads it. Programs made from STEP parts move,
most by a few thousandths of a millimetre; programs made from STL files do
not change. A profile may start, and put its tabs, elsewhere along the same
outline. Roughing may leave a slab up to a stepdown thick over the crown of a
dome, where before it took a level at the crown: it finds a crown only where
the mesh happens to have a triangle lying level there, and the new mesh of a
dome may have none.

**Ramp no longer cuts into an inside corner.** Where two rounded edges
of a pocket's floor met in a mitre, ramp could leave a point or two of a
lap a few thousandths of a millimetre too deep in the corner, and the check
failed the job. A point ramp cannot put back on the part is now raised
until the tool clears it.

**Shapes held in ogeom's own form no longer load.** `camcraft_import::native`
(`load_shapes`, `load_native`), for programs that held their solids as
ogeom shapes, is deleted with ogeom.

**A V-bit or a drill point is held up by the edge of a lone triangle.** Over
a single triangle, or at the open edge of a surface, a cone could be set
lower than the surface there, where a steep edge ran out from under the
cutter's rim. On a closed part the triangle beside it held the cutter at the
right height, so none of the programs camcraft is tested with changes.

**A place just inside an area's topmost edge is no longer taken as
outside.** The index that operations ask whether a place is inside an area,
Adaptive clearing most of all, could call a place outside if it lay less
than a rounding (about a millionth of a millionth of a millimetre) under
the area's highest point. None of the programs camcraft is tested with
changes.

## 0.25.0 — 2026-12-16

**Fields in two fixture cards no longer act as one.** In a setup's Fixtures
tab, the fields of two fixtures of one kind (two clamps' X, Top and
Clearance) were one field to the window, so typing or dragging in one card
could act in the other. The same was so of a value worked out from the row
above it: an operation's feed per revolution, and a tool's surface speed,
chip load and feed per revolution. Each is now a field of its own, and a
test holds every panel of a job and both libraries to that. No program
changes.

**The model you select stands out in the view.** A model selected under
Models, or a layout's model, now has its edges drawn in amber on every
copy, so you can tell which one the panel is showing. A selected model
fixture is drawn in amber as before. Nothing is outlined while Simulate is
on. No program changes.

**A model can have an origin of its own.** A layout placed a model by the
zero in its file, which could be anywhere on it or off it. A model's panel
now has an Origin row. Choose a point of the model's box, such as a corner
of its bottom, or click Pick a corner… and click a corner of the model in
the view. A layout's position then puts that point where it says, and a
layout's rotation turns the model about it. The point stays the same point
of the model when you turn or scale it, and faces and points picked on the
model stay where they were. The origin is marked in the view while the
model is selected, and ↺ goes back to the file's zero. The model's panel
also has Face up… and Face down…, which turn the model in every layout. A
job file without an origin means what it did, and no program changes.

**A model follows its numbers at once.** Turning, moving or scaling a model
or a layout's model was slow: the model vanished and came back a moment
later. The view now shows the change in the same frame, while a number is
dragged and on Enter, and the camera stays where you left it. The exact
model is still worked out off to the side and takes over with no visible
change. Its panel keeps its rows meanwhile, its size as drawn and what was
measured of it before, so nothing on screen jumps. Picking in the view
waits the moment it takes, and says so. A model's file is read once;
turning or scaling it no longer reads it again. No program changes.

**Laying a model again says why it waits.** Sometimes you choose a model
that a layout already lays (from the layout's Models +, from the model's
*Lay in*, or by dropping it on the layout) while the layout's models are
still being placed. Nothing is added then, because there is nowhere known
yet to set the new one clear of the others. The log now says so, in the
same words as Duplicate. Before, the choice did nothing and said nothing.
No program changes.

**A fixture from a model file.** The + beside a setup's Fixtures, and the
Fixtures tab's Add, offer *Model from a file…*. It opens the same dialog as
Add models. Each file chosen is added to the job as a model and made a
fixture of that setup, where its file puts it. It is not laid in a layout,
and the setup does not machine it. A STEP file of several parts asks first,
as adding models does. No program changes.

**Select several rows in the tree.** Ctrl+click adds a row to the selection
or takes it out, and Shift+click selects every row from the one last
clicked. Rows of one kind under one parent go together: the job's models,
one layout's models or stocks, one setup's operations or fixtures, setups,
layouts, variables or NC programs. The Delete key, and Delete, Take out of
layout, Duplicate or Turn off in the menu of one of them, act on them all
as one step to undo.
One that cannot be deleted, such as a layout a setup needs, is said in the
log and the rest are deleted. The panel shows the row last clicked, with a
line saying how many are selected. The Delete key is new for one row too.
No program changes.

**Delete says delete.** The tree's menus, the panels' buttons and the log
said *Remove* for things that go from the job entirely: a model, a layout, a
stock, a fixture, a setup's place, a tool's section or preset. They now say
*Delete*, as setups, operations, variables and NC programs already did.
Where a thing leaves one place and stays in another, the app still says
*Remove*, or *Take out of layout* for a layout's model: a model taken out
of a layout, off a sheet or out of what a setup machines, a job off the
recent list, faces out of a selection, a formula whose value stays. The
undo menu says *remove model bowl from layout bed* for a model taken out
of a layout. No program changes.

**What the checks find is said plainly.** Every check's message, and every
warning an operation carries, is now whole sentences in everyday words: what
is wrong, where, and what to do about it. "simulator: finished stock is
below the part in 12 column(s)" is now "The program cuts into the model, up
to 0.412 mm deep.", and "3 rapid(s) pass through the part" is "3 rapid moves
go through the model." A count is said in the singular or the plural, never
"move(s)". The codes, what each check finds and its level are as they were,
and no program changes.

**The Checks window puts what needs looking at first.** Failures come
first, then warnings, each as its sentence with a **Show me** button that
moves the view there, and its code small and quiet at the end of the line.
The warnings an operation gives as it is made, such as a cut left out where
the tool's holder would hit the stock, are listed there too: they turn the
setup's mark amber, and the window did not show them before. Notes and the
checks that passed are folded away under one line. When nothing failed or
warned, the window says "No problems found." and no more. It opens 560
pixels wide, and as tall as what it lists, up to most of the view's
height, scrolling only past that. It can still be moved and resized, and
keeps the size it is given. No program changes.

**A red or amber mark in the tree says why.** Hovering a setup's red or
amber mark shows the first thing its checks found, in plain words, and how
many more there are. An operation's amber mark does the same for its own
warnings. A click on either selects the row and opens the Checks window. A
hollow amber mark says the setup has changed since it was generated, and
that generating it again brings it up to date. The hover counts the
warnings an operation gives as it is made with the checks' own, as the
Checks window lists them. No program changes.

**What the checks find is said in the job's unit.** In a job in inches every
check's lengths and places are in inches, to four places
(`X0.4724 Y1.5748 Z-0.1181`), with feeds in in/min and speeds at the edge in
ft/min, as the app's fields round them. So are the warnings an operation
gives. A job in millimetres says exactly what it said before. The command
line's report gives the same sentences. No program changes.

**A new fixed box sits the models on the bed.** A new fixed box stock was
placed with its top level with the models' top, so the spare stock hung
below them. Its bottom is now level with the models' bottom, and the spare
stock is above them. It is still centred along X and Y. A job file means
what it did, and no program changes.

**A new stock leaves room round its models.** A new stock round its models
started 2 mm larger than them each way, too tight for clamps. It now starts
25 mm larger along X and Y on each side, or 1 inch in a job in inches, and
still 2 mm (0.08 inch) over the top and nothing below. This is a new
stock's starting size only: a job file means what it did, and no program
changes.

**In inches, new things start at round sizes.** In a job in inches, what the
app makes started at the millimetre values turned into inches, so a new box
was 11.811 by 5.906 by 0.984 inches and the retract height 0.1969 inches. It
now starts at the round inch value a person would type: the box 12 by 6 by 1
inches, the retract height 0.2 inches, the cutting feed 50 in/min. This holds
for everything the app makes: models, stocks, sheets, clamps, operations,
tabs, and new tools and machines in the libraries. The panels show these
values as defaults, and Reset goes back to them. What keeps the tool clear
of the stock or a clamp is rounded up, never down. A job file that leaves a setting out still
means the millimetre default, and changing a job's unit changes no value in
it. Every value, in both units, is listed in
[docs/jobs.md](docs/jobs.md#what-new-things-start-at-in-inches)
([decision 0113](docs/decisions/0113-round-inch-starts.md)). No program
changes.

**A layout can hold the same model more than once.** Until now a model could
be in a layout only once, so five bowls in one board meant five copies of
the model. Now a layout's models are a list, and the same model may be in
it any number of times, each where its own transform puts it. *Duplicate*,
on a layout's model in the tree or in its panel, adds another of it at
least 10 mm (0.5 inch in a job in inches) clear of the others, and adding a model the
layout already holds, or dragging a copy of it there, does the same. The
tree shows the first by the model's name and the others numbered:
*bowl*, *bowl (2)*, *bowl (3)*. A face picked on the model is cut on every
one of them, and a stock round the models is round all of them. Two that
overlap seen from above are refused, naming both, since each would be cut
where the other stands, and a work zero picked on a model laid twice is
refused, since it is no one place. A model a sheet lays is still on it once:
the sheet's copies repeat it. No program changes.

**A model can repeat in a row or a grid.** A layout's model that no sheet
lays has *Repeat* on its panel: *Copies across*, *Copies down* and the *Gap*
between them, 10 mm to start with (0.5 inch in a job in inches), up to
1000 copies in all. Each copy stands its own size and the gap from the one
before, the stock round the models grows round all of them, and each
operation cuts every copy before the next one starts. The tree shows the
model once, with its count beside it. In the job file it is
`repeat = { across = 3, down = 2, gap = 10.0 }` on the `[[layout.part]]`,
and its numbers can be formulas. A job that repeats nothing posts the same
programs as before.

**A new job opens on Models.** A new job opened with its setup selected and
the view saying "It can't be arranged. Its panel shows why", which said
nothing of what to do. It now opens with Models selected, whose panel says
there are none yet and offers Add models, and the view says nothing. A
setup that cannot be shown for another reason says to select it in the tree
to see what to fix. The hover text over the tree's empty space is gone: it
explained nothing and lay over the Simulate switch. In the Job panel the
sentence under Unit is gone, which the row's help already says, and the Log
button is under the job's settings, not at the end of the panel's heading
where it was easy to miss, and has an edge so that it reads as a button.
The Variables and Models panels no longer open with a paragraph saying what
a variable or a model is. No program changes.

**Grain is asked only of what has one.** A stock's panel offered "Grain
runs" for plywood, MDF and plastics, which have no grain to cut by. It is
now offered for solid wood only, and choosing another material clears it. A
job file that already gives a grain for one of those still reads and still uses
it, and its panel shows the row so that it can be taken out. A steel with no
grade chosen reads "not set, using mild". No program changes.

**A model's file can be changed from its panel.** Under a model's file name
is a Browse button that chooses another file for the model, as Find it
elsewhere does for one that is missing. A model's and a material's "Kind" is
now "Type". Every + in the tree always shows, where a group's showed only
under the pointer. No program changes.

**The view follows a number as it is dragged, and a whole number has
arrows.** A field that is dragged writes its value as it goes, where it
wrote only when let go, so the view, a sheet's drawing and everything else
follow the drag; the whole drag is still one step to undo and Escape puts
the value back. A whole number's field, such as a count of copies, has a
pair of small arrows that step it by a click, ten with Shift. No program
changes.

**A sheet's drawing no longer has lines shooting across it.** The outline
of a model cast from a fine mesh, a round one above all, was drawn with a
spike across the whole drawing at every point where it turned back on
itself. And each model's row on a sheet's panel has its own fields, where
the rows shared one. No program changes.

**Generating shows each run's row always.** One run's row, with a segment
for each operation, showed only while the pointer was over the overlay or
after its arrow was clicked; the arrow is gone and the row always shows. An
operation's name in its segment is dark over the filled part and light over
the rest, where it was light on the fill until the segment was half full. No
program changes.

**What a run found is said plainly, with one button to see it.** Beside
*Generated* the dock said *NOT verified: 0 gouged column(s), deepest 0*
whatever was wrong. It now says *No problems found*, or how many problems
there are and *Do not run this program*, or how many warnings there are to
look at, with a Show button that opens Checks. It counts the warnings an
operation gives as it is made with the checks' own, as the Checks window
lists them. Simulate is a button that stays lit while it is on, where it
was a tick box. No program changes.

**A file dialog opens at once.** A button in a panel or the tree that opens
a file dialog, Add models above all, sometimes did nothing until the pointer
moved: the dialog was shown by the next drawing of the window, and nothing
asked for one. No program changes.

**A job knows the files it wrote.** Two jobs saved in one folder both write
`Setup-1.nc`, since every new job's first setup is `Setup 1`. Posting the
second wrote over the first job's program without a word, and could remove
its other programs, while the first job still showed as up to date. A job
posted from changes that were then not saved did the same to itself: it
opened again as up to date beside a program made from the changes that were
thrown away. A job now records each file it writes
([decision 0112](docs/decisions/0112-a-job-knows-the-files-it-wrote.md)):

- An NC program is up to date only where the files in its folder are the
  ones the job wrote. Otherwise its dot is red and says *Not on disk* or
  *Changed on disk*, with the file's name. `camcraft job` warns of it, and
  its JSON report says where each NC program stands (`standing`,
  `not_as_posted`).
- Posting writes over a file only where this job wrote it and it is
  unchanged. For any other file the app asks first, naming the file and what
  it is. `camcraft job --post` refuses, and the new `--replace` writes over
  it. *Post automatically* never replaces such a file: it stops for that NC
  program and says why.
- Posting removes only files this job recorded writing that are still as it
  wrote them. Another job's programs in the same folder are never removed.
- A job saved under another name (*Save as*) is a new job that has posted
  nothing. Before, it showed as up to date beside the other job's programs.
- Closing a job that has posted since it was last saved says so.

A job saved by 0.24.0 or earlier is asked nothing about its own programs:
its next posting takes the programs camcraft wrote under its names as its
own, as every posting did before, and records them. `camcraft job --out DIR`
writes over what is in `DIR` as before, and no longer removes anything
there. A job file that records its files is not read by 0.24.0 or earlier.
No program changes.

**An edit undone no longer leaves a setup up to date with operations
missing.** Changing an operation cuts the setup's run back to the operations
before it, and the setup is generated again. Where the change was undone
before that was done, or after generating it had failed, the run cut back
read as whole and up to date. Post then wrote a program without the
operations cut from it, with nothing to say so. A run cut back is now out
of date until the setup has been generated again.

**Closing a job stops its runs.** A job closed while a setup was being
generated, or a sheet arranged, left that work going on to its end, with
nothing to show it. No program changes.

**A saved file is on the disk before it replaces the old one.** A job, a
library or a program was written beside the old file and moved into place,
but nothing made sure its content had reached the disk first, so a power cut
could leave the file empty. The content is now flushed before the move, on
Windows, Linux and macOS, and on Linux and macOS the folder's entry after
it.

**A block turned over is measured as it stands.** A setup that starts from
another, such as a block turned over after its top was faced, measured its
heights and its work zero on the block as bought. Faced 4 mm and turned
over, a 24 mm block is 20 mm thick and rests on its faced side, but its
program said "24 mm above the bed", and a cut-out to just under the stock
went 4.2 mm into the bed with its tabs in the air. Zeroed on the bed, the
facing of the new top cut in the air and the part came out too thick. Such
a setup now stands on what the earlier setups left: its work zero, every
height measured from the stock's top or bottom, the fixtures' table, CC256,
and the stock's box the app, `camcraft picture` and the report show are all
measured on it ([decision 0108](docs/decisions/0108-the-stock-as-it-stands.md)).

**Each program says where Z0 is on the stock as it then stands.** A setup
posted as one program for each operation or each tool is zeroed before each
program. A program after a face that took the top away said to touch off on
the top, and a control zeroed by hand then cut 2 mm too deep. Such a
program now says where Z0 is against what is left and how to set it: on
the top as it now stands or on the bed, set to the figure it gives, or on a
corner of the top that is still uncut. A new warning, CC257, names those
programs. A setup posted as one program is zeroed once and is unchanged.

Programs change only where the stock as it stands differs from the block as
bought. In the held programs, only the line about Z0 moved.

**An operation no longer comes or goes through uncut stock.** Where an
operation's clearance height was under the stock's top, as one measured
from the model's top under thicker stock is, the tool came to its first cut
and left its last at that height. A program then crossed from wherever the
machine was, after a tool change say, straight through the stock still
standing, and every check passed. In one job it went 10 mm deep through
stock for 30 mm. Now the tool comes and goes no lower than the highest the
stock stands as the operation starts, and the safe distance over it, as it
already did over a fixture. CC106 now also fails a program whose first or
last move is under the stock's top, and says, when it passes, the height
the program comes and goes at. A program changes only where its clearance
height was under the stock's top and the safe distance.

**A slot or notch as wide as the tool is cut, not refused.** Contour, and the
finishes that cut the walls by its rings (parallel, radial, spiral and
morphed spiral), left a chord straight through the corner at the mouth of a
slot exactly as wide as the tool, a hair past the tolerance, so CC112
refused the job. Each such chord is now laid onto the wall. CC112 also says
what its figure measures: how far the tool is into the part the shortest
way out, sideways or down, and how much too low it is to clear the part
straight up. Before, it gave only the second, which beside a wall is the
wall's height: a cut 0.002 mm into a wall read as 7.950 mm. A program changes
only where its rings pass such a corner.

**Holes under stock are drilled from the stock's top.** Where stock stood
over a hole's rim, as when nothing faced it first, a drilling counted its
pecks from the rim and backed out to 2 mm over it, still inside the stock:
under 6 mm of stock, the first peck was 9 mm deep in one feed. Now each hole
is drilled from the top of the stock over it as the operation starts, and
backs out to 2 mm over that. A program changes only where stock stands over
a rim.

**A GRBL program holds one tool.** Posted for GRBL as one file for a setup,
a second tool was changed inside the program by stopping at `M0` for you to
fit it. While stopped there GRBL takes no jog, and nothing in the program
set the new tool's zero, so the second tool cut at the first one's zero: too
deep or in the air, by the difference in how far the two tools stick out.
Now one file for a setup of two tools is refused for GRBL, as it already was
for CutControl, saying to write one file for each tool, and an NC program
on a GRBL or CutControl machine starts with one file for each tool. Fit and
zero each tool before starting its file
([decision 0111](docs/decisions/0111-one-file-a-tool-where-a-tool-cannot-be-zeroed.md)).
No program of one tool changes.

**Home a GRBL or CutControl machine before running a program.** The job
guide now says so, and why: these programs lift the tool with `G53 G0 Z0`,
the top of Z only on a machine that has homed. No program changes.

**Stock left in a hole the tools cannot enter is now reported.** A hole
through the part narrower than every tool was left full of stock, and every
check passed. The same was true of a narrow slot, a deep narrow notch, and
a narrow gap between two models, which stayed joined. A new warning, CC258,
says how many such places there are, how much stock is in them and how
tall it stands, and where each is. The picture colours that stock as it
colours other stock left on the part. A rounded inside corner is not
counted, and neither is waste a tool could have reached, such as the slug
in a window cut out with tabs
([decision 0110](docs/decisions/0110-stock-in-openings-and-tabs-that-hold.md)).

**Tabs that hold nothing are now reported.** A tab's height is measured from
the bottom of the cut. A cut-out that goes 2 mm under the stock with 2 mm
tabs left its tabs wholly under the stock, and nothing held the part. The
same happened where an earlier setup had cut the stock away from the other
side. A new warning, CC259, says how many tabs hold less than half the
height asked and how much they hold. It reads the stock as it stands when
the cut-out runs. No program changes.

## 0.24.0 — 2026-12-15

**Programs no longer cut below the stock's bottom.** A finish of parallel
lines, a spiral or radial spokes round a model standing on the stock's
bottom could cut below it, into the bed. Beside a foot with nothing round
it, the tool rested against the foot's edge with its tip lower than the
foot, by up to the tool's radius. One program went 2 mm into the bed, and
no check said so. Such a finish now stops at its Bottom, which is the
models' bottom where none is given, and its leads stay above it too. This
holds for every finish laid over the part: parallel, spiral, radial,
morphed spiral, pencil, project and morph. A new warning, CC256, says when
any program goes below the stock's bottom where nothing in the job asks it
to. A cut-out with a Bottom below the stock, and a hole drilled through, are
asked for, so they get no warning
([decision 0104](docs/decisions/0104-nothing-below-the-stock-unasked.md)).
A program changes only where its finish, or a lead onto or off it, went
below its Bottom.

**The model's panel shows what the model measures.** Select a model and its
panel now shows, under *Measured from above*, its tightest wall corner, its
floor corners, its smallest hole, its deepest pocket and its lowest point,
in the job's unit. These are the lines `job` and `post` log. The model is
measured in the background, so the window never waits. The panel says
*Measuring the model…* until the figures are ready. They are kept until the
model, its rotation or its scale changes. The command line's lines now use
the same short labels as the panel: *Tightest wall corner* in place of
*Tightest corner between two walls*, and *Floor corners* in place of
*Where walls meet the floor*. No program changes.

**The flat finish climbs along walls.** Cut from the outside in, as a new
flat finish is, its first ring runs along the walls round each flat. It used
to go the same way round as the rings inside it, which put the walls on the
conventional side. Now it goes the other way, with the walls on the climbing
side, for the way your spindle turns; a ring round an island goes the other
way again, and a ring between two walls climbs along both. The rings inside
still climb against the floor left to cut. The path is the same length; only
the way round changes. A ring that runs mostly along open edges, with
nothing past them, keeps its way. Programs with a flat finish cut from the
outside in may change: post them again
([decision 0106](docs/decisions/0106-flat-rings-climb.md)).

**Every program says where its work zero is.** Two comment lines under
the program's header say where the zero is, on which work offset, and where
Z0 is against the stock, in numbers you can check with the tool. Where Z0 is
on the bed or on the top of the stock, they say which to touch off on:

```text
(Work zero G54: the model's own zero, X2 Y2 mm from the stock's front left corner)
(Z0 is on the bed, under the stock. Touch off Z on the bed.)
```

So a program zeroed on the top is not touched off on the bed by mistake,
which cuts a stock's thickness too deep, whatever kind of work zero its setup
has. Every program changes by these two lines and nothing else. Every
built-in post's revision is raised, so a setup posted by an earlier build
shows as out of date: post it again.

**Generating no longer moves the dock.** While a setup generates, its bars
fade in over the foot of the 3D view, on a dark band: a thin bar for all,
the percent and time, and a line saying what is being done, with a row for
each setup where several generate, or when you point at the band or click
its arrow. The band lingers a moment at full when all is generated, then
fades out. A drag that starts on it still turns the view. The dock keeps
its size and layout throughout, and Stop now appears where Generate was, at
the right end of the dock's line
([decision 0103](docs/decisions/0103-generating-over-the-view.md)). No
program changes.

**Each setup's Stop fits in a small window.** In the band over the view,
each setup's Stop button is always wholly in sight at its row's right end,
however small the window. Where the row is short of room, its bar gets
shorter first. Then the setup's name is shortened, and hovering it shows it
whole. No program changes.

**Fixtures have a tab and a place in the tree.** A setup's panel has a
Fixtures tab, between Models and Position, with how many fixtures the setup
has. Its first line says what fixtures are and that camcraft keeps the tool
clear of them. In the tree, each setup now has two groups, Operations and
Fixtures. Each has its own + and shows *none* when empty. Click a fixture to
see its card on the Fixtures tab, with the fixture lit in the view.
Right-click one to copy or remove it. A fixture you add is selected, so its
card is in sight. No program changes.

**A long machine name no longer wraps the NC program's link.** "See it run
on" and the machine's name stay on one line, cut short where the panel is
narrow, and the whole name shows when you point at it.

**A setup's status words wrap clear of its Checks button.** The line at the
top of a setup's panel that says where the setup stands wraps in the room
beside the Checks button. In a narrow panel the words no longer run under
the button. No program changes.

**A new setup is zeroed on the bed.** Its work zero is now at the bottom,
front-left corner of the stock, where the stock sits on the bed, not on its
top. Touch the tool off on the bed. The same corner is used when you change
the work zero back to the stock from a picked point or the model's zero.
Under the setup's small top view, a line now says where the zero is and
where to touch off. Check the Height before you touch off. A program zeroed
on the top but touched off on the bed cuts a stock's thickness too deep. A
program zeroed on the bottom but touched off on the top cuts a stock's
thickness too high, in the air. Setups already saved keep their work zero,
and no program changes.

**A model's measures help you choose a tool.** For each model, `job` and
`post` now say what a tool coming down from above has to fit, as the model
lies in the job. The tightest wall corner says how large a tool
can be and still cut that corner fully. Where a wall meets the floor, they
say whether the corner is sharp or rounded, and how round. They give the
smallest hole and whether it goes through. They give the deepest pocket:
how deep it is and how wide. A STEP model's measures are exact. An STL
model's are estimated from its triangles, and the lines say "about". The JSON
report has the same figures under a new key, `models`. Nothing is measured
until it is asked for, so a job opens as fast as before. No program changes.
[Decision 0100](docs/decisions/0100-a-models-measures.md) says how they are
found.

**More shapes beside the box.** The Models menu in the tree now adds a
cylinder, a tube, a cone, a sphere, a dome or a wedge as well as a box, with
no drawing needed. Set its sizes on the model's panel. Each size can be a
formula. A round shape stands on the zero with its middle on the Z axis. A
wedge stands as a box does, its corner at the zero. Its round faces are true
cylinders, cones and spheres, as a STEP file's are, so they are measured
and picked as exactly. In the job file a shape is written
`shape = { kind = "cylinder", diameter = 40.0, height = 20.0 }`. A cone's top
cannot be wider than its bottom: turn the cone over with the model's
rotation instead. No program changes.
[Decision 0102](docs/decisions/0102-shapes-a-job-makes.md) says why.

**CC244 notes only passes that are meant to go one way, and reads a
left-hand cutter the right way round.** A grain finish's lines go back and
forth by design. Only its turns round the steep rings are meant to go one
way, so its lines are no longer noted for cutting conventional. On the held
grain job, 15 of 125 passes were noted before, none of them truly; now 1 of
its 2 turns is, the one round the outside, and that note is true. A tool
whose spindle turns counter-clockwise climbs with the stock on its left. An
operation that clears stock with one was read as cutting conventional and
noted; it is now read the right way round, and the note says which way the
spindle turns. The JSON report's `sense` has a new count, `held`: the passes
meant to go one way. The Analyze tab counts the passes against the way among
them. No program changes.

**How a finish meets the wood's grain**, where the stock says which way its
grain runs ([decision 0097](docs/decisions/0097-cut-by-the-grain.md)): for
every stretch of a finishing operation's path, whether it makes its surface
with the grain, against it (where fibres rise out of the surface ahead of
the edge and can tear), or neither, on sloped ground as on walls, and
whether it cuts conventional or climbing there. No program changes: it is
something to look at, the first step towards cutting by the grain.

- The toolpaths can be coloured by **grain**, offered where the setup's
  stock gives one and is not a metal: with in blue, neither in grey, against
  in amber, and against conventional drawn wide.
- The Analyze tab's figures say, for each finishing operation, how far it
  cuts against the grain, how much of that conventional and how much
  climbing, and how far with it.
- `camcraft picture --color-by grain` draws the same, stretch by stretch,
  with the grain's arrow and each operation's figures in its legend; the
  JSON report has them under `load.grain`.
- CC240, walls cut conventional against the grain, says and fires as
  before; it now reads the same measure, and says when the stretches were
  fed slower.

**Use grain direction**, a new switch on the Passes tab of every finishing
operation, off unless you turn it on: the finish is fed slower where it cuts
against the grain, most on the worst stretches (a wall at about 60° to the
grain cut conventional) and less on milder ones; easing changes only the
feeds. *Feed against the grain* sets the feed on the worst stretch,
50% of the cutting feed unless you say. Where the tool gives its flutes and
the operation its speed, no stretch is slowed so far that the chip gets
thinner than an edge cuts cleanly. The 50% is reasoned, not measured: a test
cut in your own stock says what suits it. At ordinary finishing feeds the
chip is already thin, so it slows little: on the trial parts a scallop's
feed against the grain came down by about a seventh, a contour's not at
all, and no finish took more than 1% longer. The switch is shown only where
the stock gives a grain and is not a metal; turned on without one, CC255
warns that nothing was eased, turned or ordered. Programs with the switch
off do not change.

- The Analyze tab's grain row, the JSON report (`load.grain.eased`) and
  `camcraft picture --color-by grain` say how much of the length against
  the grain was eased, the slowest feed and the mean feed asked, by the
  percentage and as cut, and how much the chip's floor held faster.
- The run's line for an operation says how much was eased and how much
  longer it takes.

**Use grain direction makes a finish that cuts both ways climb against the
grain.** A ring is cut the way that climbs more of it where the grain
rises into the surface, and what a ring or a line would still cut
conventional there is cut on its own, from its other end, so the edge
presses the fibres in rather than lifting them. It covers scallop, parallel,
radial, spiral, morphed spiral, pencil, contour, ramp, project and morph
set to both ways; a finish set to one way, the flat finish, the 3D spiral
and the grain finish are not changed. It costs lifts, and time: on the trial
parts a scallop took no longer, lines 7% to 43% longer, spokes and spirals
up to 20%. Programs with the switch off do not change.

- The JSON report (`load.grain.ways`), the run's line, the Analyze tab's
  grain row and `camcraft picture --color-by grain` say how many rings and
  lines were turned, how many stretches were cut backwards and how long
  they are, and how much is left conventional against the grain.
- CC240 says, for a finish turned so, how much could not be turned and why.

**Use grain direction** also orders a wall's passes on a contour, a 2D
profile and a 2D chamfer, where corners break out: each pass round a wall
starts halfway along a side that runs with the grain, never at a corner or
on end grain, and each outside corner where the cutter would run out of end
grain onto a long side already cut is cut first, on its own, from past the
corner and a cutter's width along the end, so the fibres that split off
there go with stock the pass takes after. A contour does each such corner
at every level one after another, without lifting where the stock as cut
allows. It costs time: on the trial parts a contour of six levels took 11%
to 29% longer and a profile of two levels 15% to 36%. A ramp finish starts
each wall on long grain too. Programs with the switch off do not change.

- The run's line, the Analyze tab's grain row, the JSON report
  (`load.grain.walls`) and the picture's grain legend say how many corners
  were weak and how many were cut first.
- `camcraft picture --color-by order` colours the paths from the first cut
  to the last and numbers each place the cutter comes down.

The tree is easier to read at a glance
([decision 0095](docs/decisions/0095-how-the-tree-is-drawn.md)). Nothing it
does has changed, and no program changes.

- *Job* is the tree's title. Variables, Models, Layouts, Setups and NC
  programs are sections, headed in small spaced capitals (folded, with how
  many each holds), a hairline and some room above, as the panels' sections are.
- Each row has a small picture of what it is: a variable, a model, a stock,
  a layout, a setup, an NC program, and an operation's family (clearing, a
  finish over the surface, an outline in 2D, holes).
- Status stands in one column at the right end of the tree, the same on
  every row, saying what it means on hovering; the playhead's mark is at the
  row's left, so the two are not mistaken.
- Times, *untested*, a machine and the like stand right-aligned in their own
  column. In a narrow tree they give way before a name is shortened, and are
  said on hovering the row.
- A row's + shows while the row is under the pointer, chosen or has the
  keyboard; a section's + always shows. Tab and the + key reach it as before.
- A layout's Stocks and Models are quieter lines; an empty one says *none*.
- The row chosen is lit across the whole tree; the setup the view shows is
  in SemiBold, so the two are told apart.

A setup's panel says which layout it cuts in a **Layout** row above its
tabs, and chooses it there: the same setting as its place's card under
Position. A setup with several places says what they hold (*3 places:
board ×2, lid*), and a click opens Position. In the tree, where the job has
more than one layout, a setup's row says which it cuts.

The **3D spiral** and the **grain finish** no longer refuse a part whose
stock is its own outline with no margin and whose sides are upright, as a
block with a hollow in its top: *the band's borders meet at vertex …*. The
edge of where the tool may stand was exactly where the tool beside the
part's side touches it, and rounding cut the ground into slivers there. Their
area now reaches a tolerance past it, and the spiral goes down the block's
sides to the Bottom as it does with a margin
([decision 0051](docs/decisions/0051-one-spiral-that-follows-the-edges.md#the-area-a-tolerance-past-the-sweep-2026-12-11)).
Jobs whose stock has a margin cut as before.

**Scallop climbs** unless asked otherwise, as contour and the 3D spiral do
([decision 0096](docs/decisions/0096-scallop-climbs-unless-asked.md)). It
cut both ways: each ring toward the side still to finish, and each open
pass, where a boundary, a slope limit or a face avoided cuts a ring open,
from whichever end was nearer. Inside a hollow, as a bowl, that put the
wall the cutter meets on the conventional side. A new scallop, in the app
or from `camcraft post --strategy scallop`, now climbs: each ring goes the
way that makes the surface it leaves on the climbing side: on a slope the
slope's, round a hollow and round a boss alike, and nearly level the side
still to finish. Coloured by grain, a bowl, an oval hollow and the dish
roughed and finished so, with the grain along X, cut 1 mm, none and 2 mm
against the grain conventional, where they cut 1,475, 1,027 and 238 mm.
A ring that runs both along a hollow's wall and round a boss's foot, as in
a pocket with a dome, climbs where most of it is; one running over a top
the stock leaves bare goes the way the rim it dips over asks. The checks
(CC244) may still note the innermost ring on a hollow's floor, where it
rounds up into the wall, and a ring that runs both round a boss and along
a wall.
*Direction* still offers both ways, which cuts as it did, for fewer links.

- Job files are format 5. A job saved before keeps its meaning: a scallop
  that left its direction out is read as cutting both ways, and saving the
  job writes `direction = "both-ways"` into it.
- An NC program posted before from a setup with such a scallop, or one
  asked to climb, shows as out of date once, with that scallop named as
  changed. Posting it again writes the same program for the first; a
  scallop asked to climb now climbs as above.
- Where every ring is closed, as on a bowl, climbing costs nothing. Where
  rings are cut open, each open pass is cut the way asked and the tool goes
  back to its start: on the 3D test part's scallop kept to ground under
  30°, 13 lifts instead of 5 and 9% longer at the feeds asked.

**The checks read a finish's direction at the surface it makes** (CC244,
[decision 0058](docs/decisions/0058-does-the-path-make-sense.md)). A
finishing operation asked to climb or cut conventional is now held to how
its edge meets the surface it leaves, the walls at its side or the ground
under it, read as the grain's figures read it, wherever a ball's, a
bullnose's or a V-bit's end makes it; level ground, where the edge has no
way along the surface, counts as both. Where only a cutter's upright side
cuts, as a flat cutter's going along, its side is the one making the wall
and is read as before. Before, a finish was read by where most of what it
took lay, so a scallop that climbed noted rings that made all their
surface climbing: 29 of a bowl's 130 rings, where now 1 of 63 is, the
innermost on its floor. A pass of any operation is now noted only where
more than half of all it cuts goes the other way, what it cuts on both
sides counting as not; it was more than half of what it cut on one side,
so a profile cutting a slot was noted for the few millimetres it cut on one
side, and a ring cutting on both sides all but 1% of its way for that 1%.
The report's `passes` counts every pass that cuts. An operation that clears
stock, a pocket, an adaptive or a facing, is still read by its chip,
and where a ball, a bullnose or a V-bit cuts with its end that chip's side
is now where the end's cut lies, on a wall the wall's side, rather than
its upright side's. The report's `sides_read` says which reading an
operation's figures are. Figures and notes change: the held
dish's 3D spiral, asked to climb, reads conventional round its boss. No
program changes.

**Which choice is on, at a glance** ([decision 0098](docs/decisions/0098-how-a-control-says-it-is-on.md)).
A row of choices, such as millimetres or inches on the Job panel, was a row
of buttons whose chosen one had a faint tint and its words in the accent,
weaker than the words of the one not chosen. Now:

- A row of choices is one sunken track; the chosen option is a piece filled
  with the accent, its words heavier and the strongest in the row, the
  others quiet.
- A ticked box is filled with the accent; an empty one is a plain frame.
- The top line's Tools, Machines, Settings, Checks and Log, a job's tab, the
  Display button and an option in a drop-down list, while on, have the
  accent's tint and an edge in it, with heavier words; off, quiet words.
- A tab showing has heavier words beside its underline.
- In every bundled theme the words of what is on are the strongest, and a
  theme whose accent is pale gets a deeper one for these fills.

**Plainer words** on the Models, Layouts, Setups and NC programs panels, the
Variables panel, a layout's and a stock's panel, the tree's hovers and the
machine and tool editors, for a person opening the app for the first time.
The libraries say they are *saved automatically*; a machine's editor says
that its changes apply to every job that uses it and that NC programs made
for it will need to be generated again; the Nose, Motion, Holder, Presets
and Post tabs say first what they are; a nose and a holder are made of
*sections*.

**The whole app speaks plainly.** Every help line, panel note, hover and
status line was gone over for a reader new to it: it says what a thing is,
then what it is for, then what to do, in full sentences that speak to you.
About 480 texts changed. Among them:

- A setting left empty reads *not set* everywhere, where it read *not said*
  or *not given*; a spindle that may reverse, and a tool that may cut at its
  centre, offer *Not sure*, which is not checked.
- The Spindle tab says what its limits are, where to find them and what
  happens when a job asks for more; the Motion tab says that its numbers
  make the run times close to the machine's, and that without them times
  come out too short; each Motion row says where the number is found.
- *Material* is only what a stock or a tool is made of; the block on the
  machine is the *stock*.
- Analyze, the playback readout and the view's speed shading speak of the
  *set feed*, where they said the *feed asked*.
- The Nose tab puts its drawing above its sections where the window is too
  narrow for both, so the sections and the words under them are no longer
  cut off.

**Stock, not material, everywhere.** The block on the machine, and what
is left of it, is the *stock* in the checks' messages, the command line's
report and picture, and the guides, as it is in the app. *Material* is
only what a stock or a tool is made of. The time the tool cuts reads
*cutting*, beside *in air*: in Analyze, in the chip, power and path notes,
and in the legend of `camcraft picture --color-by grain`. No program
changes, but for the comment a chamfer mill from the System library
brings to a new job: it now says not to plunge it *into the stock*.

**The tree's pictures**: a variable has sliders, a setup three axes with
arrowheads, a finish a mountain and a hole a drill, each read as a picture
at the size it is drawn.

**A model's panel** says what is so of it in rows under its settings: its
size along X, Y and Z as the job reads its file, what kind of model it is, what its
numbers were read as, how many bodies its file holds, its volume where it is
closed, where its file's zero is on it, the layouts it is in and the setups
that cut it, and what reading its file warned of.

**A layout's Stocks and Models only fold.** A click anywhere on one folds
or opens it, as its chevron does, and no longer selects the layout; under
the pointer only its chevron lights. One holding nothing does not answer
the pointer, apart from its + and its right-click menu.

**A layout's zero is a small grey cross**, not the coloured axes of a
setup's work zero, which a layout does not have, and is drawn only where the
layout places a model by position; under the pointer it says that the
layout's positions are measured from there. A model shown alone marks its
own zero the same way. Display calls the switch *zero*, and the layout's
outline *stocks' outline*.

A **model can now be turned and scaled**, for a file drawn the wrong way up
or at the wrong size
([decision 0099](docs/decisions/0099-how-a-model-reads-its-file.md)). The
model's rotation and scale apply in every layout that uses the model. A
layout's rotation and scale are added on top, in that layout only. The model's panel has **Rotation**,
**Quarter turn** buttons (*X +90°*, *Y +90°*, *Z +90°*) and **Scale**, and a
layout's model says when its model is already turned or scaled. In the job
file they are `rotation` and `scale` under `[[model]]`. A job that does not
use them is read, cut and written as before.

## 0.23.0 — 2026-12-10

Settings' **Tool library** is now **Shared folder**: one folder for what
should be the same on every computer you use camcraft on
([decision 0092](docs/decisions/0092-the-shared-folder.md)). It holds the
tool library, the machine library with the post files its machines name
beside it, your own themes, and the settings that are the same everywhere
(units, decimals, dragging, generating, the theme). Where the folder is, and
the window's size and layout, stay each computer's own.

- A folder that holds a file uses it; one without gets this computer's copy.
  The folder you kept the tool library in becomes the shared folder, and the
  rest is copied into it as the app starts.
- Nothing is written over a file another computer changed since it was read
  here. The machine library now keeps this rule as the tool library did, is
  read again as its window opens, and has **Read again**. A setting changed
  on two computers keeps both changes.
- Changes made on another computer are taken up as the app comes to the
  front and as Settings opens.
- A folder that cannot be reached is said in the Log and in Settings, and
  this computer's own copies are used until it is back; what was changed
  here meanwhile is not written over the folder's files.
- `CAMCRAFT_TOOL_LIBRARY` and `CAMCRAFT_MACHINE_LIBRARY` still say where
  their library is, over the folder. The command line reads no library and
  no setting, as before. No program changes.

What the view shows is now the thing selected in the tree, or the last thing
selected that has a shape: a model, a layout or a setup
([decision 0093](docs/decisions/0093-what-is-shown.md), stage 1 of five).

- Selecting the job, a variable, a group's heading or an NC program changes
  the panel on the right and leaves the view as it was, where it used to
  fall back to a setup. A caption in the view's top left corner names what
  is shown, *Setup top › 2. finish*; a click on it selects that again.
- While a model or a layout is shown, nothing of a setup is on screen: the
  panel is the model's or the layout's, and the setup left is paused rather
  than playing unseen. Selecting it again shows it where it was left.
- A *go there* (a check, a steep descent, a flag's *show me*, a mark on the
  path) selects the operation the move is in, so the view shows its setup
  and the panel that operation, then goes to the move as before.
- A model added from a file is selected as its layout lays it, shown in its
  layout, or the setup made for it, not the bare model. A box added still
  selects the model, whose panel has its size.
- Selecting an NC program no longer changes which machine's run a setup
  shows. Where a setup is written for more than one machine, *as run on*,
  at the right of the dock's line, chooses it; an NC program's panel has a
  link for each of its setups that shows it as run on its machine.
- A setup shown again after something it shows changed (a block larger, a
  place added) is fitted again; a layout or a model keeps its camera, where
  it was framed afresh. No program changes.

One switch, **Simulate**, now shows a setup cut, and a dock across the foot
of the window holds what playing back and Analyze did (stages 2 and 3 of
the same decision). The Setup, Playback and Analyze tabs, the panel's Info
and Properties tabs, and *part / cut stock* in the Show box are gone.

- Simulate is the job's, one for every setup, kept while the job is open
  and not saved. M switches it, where it switched between the part and the
  cut stock; Space plays, switching it on first.
- The dock's line says what the setup shown is (generated, out of date,
  generating and how far, not generated) with **Generate** where it wants
  it, and *as run on*. Simulating, it holds the transport and the timeline;
  opened, by its arrow or a double click on the timeline, what the tool does
  at the playhead and the analysis. Its height is dragged at its top edge
  and kept on this computer.
- Opened, the timeline lies over the analysis's graphs on the same time
  axis, so the playhead is one line through them all; beside them, what is
  at the playhead, what is read, the figures, the time by chip and the
  flags. Where the dock is narrow, they are three tabs.
- The panel on the right is always the selected thing's.
- Selecting an operation while simulating takes the playhead to its end,
  unless it already stands in it: what an operation leaves is seen by
  selecting it, in place of *go to end* in the Show box.
- An edit no longer drops the view out of the simulation: what still stands
  stays in view, the dock says *out of date*, and the new run comes back to
  the time the playhead stood at, paused. No program changes.

The dock runs the whole width of the window, under the tree, the view and
the panel, and the Show box under the tree is now the view's **Display**
panel (stage 4 of the same decision).

- Opened, the dock's graphs take the window's width, and the column beside
  them, what is at the playhead and the analysis's figures, is wide enough
  for its rows whole. Its tabs are only for a narrow window. It is at most
  two thirds of the window's height.
- The tree has the whole left column. **Display**, a button under the
  view's caption, opens a panel over the corner of the view with what is
  drawn and how: for a setup the part, the stock outline, the work zero, the
  fixtures, the toolpaths and what colours them, with their legend and
  counts; simulating, also the cutter, each operation and the cut stock's
  colours; for a layout shown alone its blocks' outline and axes, and for a
  model its axes, which could not be hidden before. Open or shut is kept on
  this computer.
- Shut, while the toolpaths are coloured by a measure or the cut stock is
  compared with the part, the legend stays in the view's corner.
- *Verified: no gouges.*, or what is wrong, is on the dock's line beside
  *Generated*; the marks on the path and the steep descents are under the
  dock's flags, each descent with *show me*.
- *At the playhead* no longer says *in air* on a cutting move of a micron or
  none, as a path has where it turns: it says the move takes too little to
  cut. The chip graph says why an operation has no chips once for operations
  alike, not in each one's stretch. No program changes.

The menu bar is now File and Edit, and the tree does more of the work:

- The job has a row of its own at the top of the tree, its unit beside it.
  Selecting it shows the job's panel, where the unit is changed;
  right-clicking it saves the job, shows its file in its folder or opens its
  log. The unit at the end of the job tabs is gone.
- The Add menu is gone: a + at the right end of each row of the tree that
  can have something added (Variables, Models, Layouts and each layout's
  Stocks and Models, Setups and each setup, NC programs) adds it, or opens a
  menu of what it can, in the words of the row's right-click menu. The + key
  (or =) does the
  same for the row that has the keyboard, or the row selected. In a narrow
  tree the rows are shortened rather than push the +'s out of sight.
- The Setup menu is gone: a setup is generated again or stopped from its
  right-click menu, and every setup with *Generate all again* on the Setups
  row's.
- The View menu is gone. **Tools**, **Machines** and **Settings**, at the
  right end of the line of job tabs, open the tool library, the machine
  library and Settings, are lit while open and close their window when
  pressed again; those windows, the log and the checks open under that line,
  so the buttons stay in reach, and above the dock. The job's log opens
  from the Job row's menu or the **Log** button on the Job panel (with no
  job open, from a **Log** button beside Tools); a setup's checks from its
  menu, the **Checks** button on its panel beside where it stands, or its
  dot where they warned or were refused. The theme is chosen in Settings.
- A right-click on a row of the tree selects it, then opens its menu, so a
  command on another setup's operation shows that setup and that operation
  first. A + selects nothing.
- The setup in bold in the tree is the one the view shows; while a model or
  a layout is shown, none is.
- While Simulate is on, the operation the playhead is in has a small mark
  on its row in the tree, which follows the playhead; playing never changes
  what is selected.
- The tree's Outputs group is called **NC programs**, on its panel and in
  the setup panel's link too; the job file still says `[[output]]`.
- A model laid in a layout is called a model wherever the app shows it: the
  layout's rows and its panel (headed *Model*), *Add model*, the setup
  panel's **Models** tab with *Models machined*, the steps to undo (*add
  model bracket to layout board*), the help and the checks' words. *Part*
  now means only the finished shape the cut is judged against. The job file
  still says `[[layout.part]]`.
- Each layout's rows are in two groups, **Stocks** and **Models**, each
  with its +: Stocks' adds a stock, Models' lays one of the job's models or
  model files. The groups show when empty and fold like any group; a click
  on one selects its layout. The quiet *stock* and *part* beside the rows
  are gone.
- Rows of the tree are dragged to where they go
  ([decision 0094](docs/decisions/0094-tree-groups-and-drag-and-drop.md)):
  a stock or a layout's model to another layout, one of the job's models
  into a layout, a layout onto a setup to place it there, an operation
  within its setup or to another, and setups, layouts and the job's models
  into a new order. Ctrl held copies a stock, a model or an operation. A
  line shows where it would go between rows, a lit row where it would go
  in; a folded group opens when the pointer rests on it, the tree scrolls
  near its ends, and where something will not take it the label says why.
  Escape puts it down. Each drop is one step to undo, named for it. The
  rows' menus do the same (*Move to*, *Copy to*, *Lay in*, *Place in*,
  *Move up*, *Move down*), and Shift+F10 opens the menu of the row that has
  the keyboard. An operation moved to another setup leaves the first
  setup's NC programs.
- The machine library's Motion tab is laid out as its Spindle tab: the same
  rows always, each saying *not said* until given, one **Start from…** menu
  that compares the four kinds of machine at a glance (their examples and
  where their figures come from on hover), a × to take the figures out
  again, and one short hint, in place of four cards of text.
- The log says "1 variable now carries its unit" where it said "carry
  their". No program changes.

Generating is shown as bars in the dock, under its line, while it goes on:
one for everything generating, its percent and for how long, then one for
each setup generating or waiting its turn, split into its operations, the
one in work named at the right with its own percent and whether it is
working out its passes or cutting them; an operation kept from the last run
is full from the start, and drawn quiet. With Simulate on they are above
the transport. **Stop**, or **Stop all**, is at the line's right, and each
setup's row has its own where there are several. The bars appear after half
a second, so a run over at once does not flash, and stay a moment at full
when it is done. In the tree, the row of the setup and of each operation
being worked on has a thin bar and its percent. The card at the foot of an
operation's panel is gone: why a run failed, and why a setup cannot be
generated, are now on the dock's line. No program changes.

Opening a job says more, on the start screen and off it:

- **A job that cannot be opened says why and what to do, once.** In place of
  a red line of the system's words for each try, piling up under the start
  screen's list, there is one message under the job's row: *Could not open*
  and the file's name, what to do (it is no longer in its folder; this
  computer is not signed in to the share, or could not reach it, so open it
  in the file manager, sign in, then try again; this account may not read
  it; or it is not a job), then the whole path and the system's own words,
  quieter. Try again opens it again where that may help, and × puts the
  message away. With jobs open, the same is said in a dialog, where before
  nothing was said at all.
- **The start screen's recent jobs say where each is.** Under each name,
  quieter, is its folder, the home folder as `~` and a long one shortened in
  the middle, with the whole path on hovering; two jobs of one name in
  different folders are always told apart. A file opened by two ways of
  writing its path (`..`, another case, `/` for `\`) is one row, and a list
  kept by an earlier build with a file twice is read with it once. A × on
  each row takes it off the list; a job that could not be reached stays
  until then.

## 0.22.0 — 2026-12-10

A job has layouts ([decision 0091](docs/decisions/0091-layouts.md)): a
model is only a shape, a layout is material and the parts laid out in it,
and a setup holds layouts at places on the bed. So one model can stand one
way in one setup and another way in the next, and a board can be cut four
at a time, one layout at four places. Blocks that stand apart are each cut
whole, one after another, with a rapid between them and no pass or link at
a feed across the gap. No program held by 0.21.0 moves. Two things to
know before moving to this version: a job it saves is in format 4, which
0.21.0 and the builds before it do not read; and every NC program posted
by an earlier build reads, once, as needing to be posted again.

- **A job has layouts: material and the parts laid out in it.** A model is
  now only a shape, a file or a box. A layout holds parts, each a model
  placed where the layout puts it, and the stocks around them, so one
  model can lie one way in one layout and another way in the next. A setup
  holds layouts, each the way up it stands on the machine (next note), and
  may machine only some of their parts, the others standing in the
  material. Its stocks are its layouts', so a top and a bottom setup of one
  layout always share their blocks.
- **A setup can hold layouts at several places** (`[[setup.place]]`, each
  with a position on the bed and a way up): a board cut four at a time is
  one layout at four places, and two different layouts can be cut in one
  setup. A setup that starts from it, turned over, starts each place from
  what was cut at that place. The work zero is one for the setup; a work
  zero or a Morph picked on a model standing at two places is refused, as
  on a sheet's copies, and so are places whose blocks overlap. Where places
  are turned so the grain runs different ways, walls are read against the
  grain block by block and a grain finish is refused. `camcraft picture`
  draws each block's box.
- **Facing no longer cuts the air between blocks that stand apart.** It
  faces each group of blocks that meet on its own, from that group's top,
  and goes to the nearest next: on four blocks 70 mm apart, the
  share of its cutting over no block fell from 42 % to 22 %, what one
  block alone has. A 2D operation given no outline, and the finishes that
  follow the part, keep to the blocks the same way. One block, or blocks
  that touch, are faced as before.
- **Blocks that stand apart are each cut whole, one after another.**
  Adaptive clearing, 3D and 2D, pocket clearing, contour and scallop used
  to go from block to block and back, level by level, some with links at
  the feed across the gaps: on four blocks 70 mm apart the rough crossed
  between blocks 37 times, 1.9 m of the travel between them at the feed.
  Now each block, or each group of blocks that meet, is cut whole before
  the next, the nearest next, and the tool goes between them by a rapid
  at the clearance height: three crossings for four blocks, each by a
  rapid. A 2D operation over blocks of different heights starts each from
  its own top, so it cuts no air above the lower one. One block, blocks
  that touch and copies on one sheet are cut as before; no program of
  them changes.
- **Jobs are saved in format 4**, which 0.21.0 and the builds before it do
  not read. A job of an earlier format is read as format 4 by a step that
  changes nothing it cuts, and is written in format 4 when it is saved:
  setups that cut the same blocks become one layout, and the note on
  reading says what was moved where. For a file written by hand: a model
  has no `transform`, its parts have; a sheet no longer lists its `parts`,
  a part names its `sheet`; and a sheet part's `rotation` is now `turns`.
- **Every NC program posted by an earlier build reads as needing to be
  posted again**, once: what is recorded of a posted program is taken of
  the job's new shape. Posting it again writes the same program, but where
  it cuts blocks that stand apart, which are now cut one after another
  (above).
- **A model used as a fixture has a transform of its own**, where it stands
  on the bed, apart from where any layout places the model. So one model
  can be a part in one setup and hold the next. A job read from an earlier
  format keeps each such fixture where it stood.
- **In the app**, the tree has a Layouts group, each layout with its stocks
  and its parts, in place of the Stocks group, and Models lists shapes
  only. A part has a panel of its own for where it stands: its position,
  rotation and scale, Face up… and Face down…, and its copies and turns on
  a sheet. A setup's Parts tab says which of its layouts' parts it
  machines, never none; which layouts it holds and which way up each
  stands are its places' (next note). A model added goes into the layout
  of the setup in hand; in a job with no layout it gets a layout, a block
  around it and a setup. Picking a setup's stock by clicking it in the view
  is gone: a setup's stocks are its layouts'. A model fixture may be any of
  the job's models, and has its own position and rotation.
- **In the app, a setup's Position tab lists its places**, each with its
  layout, which face is up and which quarter turn, and its position on the
  bed. Add place and a place's Duplicate stand a copy of a layout 10 mm
  clear of the others, and a place can be removed, never the last. Places
  whose blocks overlap are said under the places and in the view. A place's
  position is a number; it takes no formula yet. Layouts can be made,
  duplicated and removed from the tree or the layout's panel. A model
  already in the job can be made a part of another layout with Add part,
  and a part taken out of a layout without removing its model. Choosing a
  model shows it alone, as its file has it; choosing a layout, or one of
  its stocks or parts, shows that layout alone in its own coordinates; a
  setup is shown with every place.
- **The view fits what it shows by its width and its height both.** It
  fitted by height only, so a row of blocks, or anything wide, was cut off
  at the sides in a view taller than it is wide. Until it is orbited,
  panned or zoomed, it fits again when the view changes shape.
- A few rules that held sheets and fixtures apart are gone, as layouts make
  them needless: a model may be laid on sheets of two layouts, and may be a
  part and a fixture both.
- **`camcraft picture` drew a thin floor between blocks that stand apart**,
  and the simulator counted a sliver of material, a few ten-millionths of
  a millimetre, in every column cut down to the bottom of the block. Such
  a column now holds nothing. No program changes.
- **A press drawn across a text field that did not have the keyboard selected
  the wrong part of it.** The field selected all of its text as the press
  brought the keyboard, and the drag then ran from the start of the text, so
  a press at the right drawn to the left selected nothing and left the cursor
  at the left. What the press is drawn across is now selected, and a click
  still selects all of it.

## 0.21.0 — 2026-12-09

Every input of the app is one field with one set of rules. What is typed is
taken on Enter, Tab or leaving and by nothing else, nothing is clamped, a
value that cannot be taken stays in its field with why, and Tab goes from
field to field. A formula is typed into the field it is for, with the
variables it may read listed under it. A job is shown and read in its own
unit, millimetres or inches, and changing that unit keeps what every formula
comes to. Each field's range is the rule the job's checks hold its setting
to. A STEP file of several parts can be a model for each part, and a model
is turned by clicking the face that goes up. No held program moves. The
checks refuse three things they let through before: a work zero offset that
is no number, leads out of range on a thread or a pocket's finishing passes,
and a preset's stock to leave that takes the tool's whole radius. A job that
names a model's `body` is not read by 0.20.0 or a build before it.

- **A field takes what its setting's check takes, and no more.** Each
  number field's range is now the rule the job's checks hold its setting
  to, from one place, so a field no longer takes what the checks then
  refuse, or refuses what they take. Where a check holds one setting
  against another, the field does too: a fine stepdown less than the
  stepdown, a tool's flute length no longer than its shoulder, its
  shoulder than its stickout and its stickout than the whole tool, a bull
  nose's diameter at least twice its corner, a sheet's sides more than
  twice its border, a machine's fastest speed no slower than its slowest.
  A ramp's angle may be anything more than 0° and less than 90°, as the
  checks always had it, where an operation's field stopped at 45°, a
  bore's at 89° and a preset's at 89.9°; a spindle speed is at least
  1 rev/min in every field; a tool number's field no longer stops at 9999,
  which no check asked for. The checks now also refuse a
  work zero offset that is no number, leads given to a thread or to a
  pocket's finishing passes outside their range (they were used without
  being checked), and a preset's stock to leave beside that would take the
  whole tool's radius. No program changes.
- **Choices work by keyboard, one way each.** Every list that drops opens
  with Space or Enter, goes through its choices with Up and Down, takes one
  with Space or Enter and closes with Escape, the keyboard going back to
  it. A row of choices side by side is reached by Tab at the one chosen,
  and Left and Right choose the one beside it. A tick box ticks with Space.
  The units in Settings and a work zero's height (Top, Middle, Bottom) are
  rows of choices where they were round buttons, and a tool's centre
  cutting is *Not said*, *Yes* or *No* side by side, as a machine's
  reversing spindle already was. The keyboard's ring shows on a choice
  reached with the arrows after a list was opened with the mouse, and a
  list's choice too long for its column is cut short, the whole of it on
  hover, where it ran off the panel. No program changes.
- **A formula is typed into its field, and variables are easy to make.**
  Every number field keeps its formula in itself: at rest it shows what the
  formula comes to with an ƒ before it, and hovered, the formula and what
  each name it reads comes to. Typed into, it holds the formula, and opens
  over the form as wide as the panel has room for, listing under it the
  names it may read as they are typed (the job's variables first, with what
  each comes to; Up and Down to choose, Tab or Enter to put one in), what the
  text comes to now, and which unit a number without one is in. Nothing
  reaches the job until Enter or leaving the field, and a formula that reads
  a name no variable has, or cannot be worked out, is refused and says why,
  with *Make it…* to make the variable it lacks. Each number of a row of
  several (X, Y and Z; a height's offset) keeps its own formula. A field's
  menu (right-click, Shift+F10, or a click on its ƒ) makes a variable from
  its value, inserts one, removes the formula keeping its value, puts the
  setting back to its default, or leaves it out. The second field under a
  row and the ƒx button are gone (in a job in inches the ƒx started a
  formula from the millimetres). The Variables panel's values are fields
  like any other, with the same list, taken on Enter, plain arithmetic as its
  number; under each is how many formulas read it, which on hovering; and
  Tab goes from a name to its value to the next name, and on to *Add
  variable*. No program changes.
- **A job is shown in its own unit.** Its panels, the view's readouts,
  playback and Analyze show the job's unit, millimetres or inches, which is
  chosen at the top of its Job panel and shown at the end of the line of job
  tabs. Changing it changes nothing in the job: the old unit is written into
  the formulas that read it, and the log says so. Settings' *Units* is now
  *Units for new jobs* (also what the tool and machine libraries show),
  under a new *Input* heading with the most places a length shows (3 in
  millimetres, 4 in inches) and whether dragging a number changes it.
  Trailing zeros are left off in inches as in millimetres, and a small
  value keeps three significant figures, so a 0.05 mm tolerance shows as
  0.00197 in, not 0.002 in. A number may be
  typed with its unit in any field of that kind: `1ft` or `2cm` in a length,
  `40 in/min` in a feed, `45°` or `45 deg` in an angle, `40%` in a
  percentage; one of another kind is refused with why. A plain number's
  decimal comma is read as a point, `0,5`. A material's density shows in
  lb/ft³ in a job in inches; a spindle's power stays in kW. No program
  changes.
- **Fixed: what was typed into a field could be lost or left out.** A
  number typed and not yet taken was saved without it by Ctrl+S, left out
  of a Generate, lost when another operation or tab was chosen, and not
  asked about when the job was closed. Now saving, generating, posting,
  closing a job or the app, undo and redo, choosing in the tree, another
  tab, Ctrl+Tab and choosing in the tool or machine library each take what
  is typed first. Text refused in a field that is then taken away is said
  in the job's log, with what the setting still is. Each value taken is one
  step to undo, and Ctrl+Z while typing undoes only the typing. Names, free
  text, a program's file name and the filters are fields of the same kind:
  taken on Enter, Tab or clicking away, put back by Escape, refused with a
  line saying why; a filter acts as it is typed and Escape clears it. A
  program's tool number is a number field. The filter of the list of parts
  to add no longer holds the keyboard. Escape in a field no longer stops
  picking in the view. No program changes.
- **Every number field is new, and behaves the same everywhere.** What is
  typed is taken on Enter, Tab or clicking away, and Escape puts the field
  back; Enter keeps the keyboard in the field. Tabbing through a field no
  longer changes it: before, a spindle speed tabbed through could become
  18001 rev/min and a feed 1198.87 mm/min, and the stay-down level's slider
  could leave the word "most" behind as a formula. Tab now goes from field
  to field in reading order and skips the ↺ and × buttons. A field
  typed into shows its value in full, all of it selected on the first
  click. Nothing is clamped any more: a value out of range, or text that is
  no number, is kept in the field with a red frame and a line saying why
  and what the setting still is, and a value already out of range is shown
  marked and left alone. Up and Down step from the exact value (Shift ten
  times, Alt a tenth) and stop at the range; the mouse wheel does nothing;
  dragging a field starts only after a deliberate movement and is one
  change, which Escape cancels. The stay-down level's slider is a field.
  Whatever has the keyboard after Tab is drawn with the same ring. No
  program changes.
- **Changing a job's unit keeps what its formulas come to.** Where a formula
  read a number without a unit in the old unit, the old unit is written into
  it (`stock_height - 6` becomes `stock_height - 6mm`), and every formula is
  checked to come to the same; if any would not, the unit is not changed,
  and what is said of those formulas stays until they are fixed or removed.
  No program changes.
- **A STEP file of several parts can be a model for each part.** A thing
  drawn as several bodies in one file (the sides, top and back of a box)
  asks, as it is added, whether it is one model or a model for each part,
  listing the parts with their names and sizes. A part is its body alone,
  where the file puts it, `body = 3` in the job file, named by its name in
  the file where it has a free one. A whole-file model already in a job has
  *Split into its parts* in its panel, which puts its parts wherever it was
  used and carries the faces picked on it to their part, or says why it
  cannot. No program changes.
- **Face up… and Face down… turn a model by a face.** In a model's panel,
  click either, then a flat face of the model in the view: the model turns
  so that face is up (or down, onto the table), with whole angles where the
  face is square, and stays where it stood. Esc or the button again stops
  it. Laying flat parts on a sheet each with its largest face up is a click
  each. No program changes.
- **The README's picture has a light version.** `docs/images/app-light.png`
  is the same picture of the app drawn on the Catppuccin Latte theme, for a
  light page. No program changes.
- **The README is rewritten.** It is shorter and says first what camcraft
  does and how to get it, with a new picture of the app playing a job back.
  It and the other documents say camcraft is in very early development, and
  no longer describe the one machine its programs have been cut on. No
  program changes.
- **Fixed: a decimal point typed into a variable was lost.** The Variables
  panel applies a variable as it is typed and showed it read back from the
  job, where a number is kept as the number it is: `10.` came back as `10`,
  so `10.25` typed became 1025 and `0.25` became 25. A formula lost each
  space typed at its end the same way, so `a + 1` became `a+1`. A variable's
  value is now taken when it is entered, as any field's is. No program
  changes.

## 0.20.0 — 2026-12-08

A machine can number the job's tools as its tool changer keeps them, and a
V-bit or chamfer mill keeps clear of faces avoided. Under them, three things
are now written once where they were written several times: what each
setting of an operation is and what leaving it out means, what each stage of
a run is made from and so what an edit keeps, and, as a first stage, the
shape of a tool grown by a clearance. Three faults in what the app kept
after an edit are fixed, one of which posted a sheet with paths round only
some of its parts. No held program moves. Programs that can change: one the
app posted after a model was added to a setup from its sheet, after a setup
another starts from was changed, or after an operation with a narrower tool
was added, which are now as a fresh run makes them; and one posted from the
command line for two machines where a setup starts from one the two cut
differently. A job posted by this build is not read by 0.19.1 or a build
before it.

- **Fixed: in the app, a model added to a setup from its sheet could be left
  out of every silhouette boundary.** The app keeps a setup's silhouette and
  uses it again while the part it was made from is unchanged, but it told
  the part by every model the setup's stock and fixtures name, not by the
  models the setup machines. On a sheet of two models, a setup that machined
  one and was then given the other kept the first silhouette: a user's
  sheet of four trays, two of each model, was posted with paths round only
  two of them, by an adaptive clearing and a 3D spiral both kept outside the
  silhouette. Restarting the app cleared it. The silhouette is now kept by
  the models the setup machines, and one added casts it again. The command
  line was not affected, and no program it writes changes.

- **A machine can number the job's tools as its tool changer keeps them.**
  A job posted for two machines whose changers hold the same cutter under
  different numbers was right on one of them at most. A machine's
  `tool_numbers` now give a tool its number on that machine, and every NC
  program on it posts the tool under it: the tool change, the length offset,
  the tool list and a file named for the tool. A tool not listed keeps its
  own number. In the app, an NC program's panel has a *Tool numbers* card
  listing each tool it writes, its number typed there, or left empty for the
  tool's own. Changing them puts only that machine's programs out of date,
  and generates nothing again. Two tools that come to one number on a
  machine are refused, as is a number for a tool the job does not have; two
  tools of one number of the job's own may now both be used where every
  machine the job is posted for numbers them apart. A job whose machines
  give no numbers reads, saves, posts and is checked as before: no program
  changes.

- **A change to only what is read off a run, what the stock is made of, the
  machine's motion or spindle, or the post, reads the last run again without
  linking or simulating anything**: the chips, the scorecards, the times and
  the checks are worked out again on its paths, which is quicker on a large
  job. Where a wood becomes a metal, or a tool is held otherwise, the run is
  made again keeping every path, as before, and a setup that starts from
  another is linked again, as before, when what its stock is made of
  changes. The command line keeps between the two machines of one posting
  what the app keeps: where a setup starts from one the two machines cut
  differently, its adaptive clearing is now worked out for each machine,
  where the second machine's was linked again from the first's passes. No
  held job has two machines, and no other program changes (decision 0086).
- **Each of an operation's settings is described once**, with its unit, its
  range, what leaving it out means, its label, its help and its tab
  (`camcraft_core::job::entries`; decision 0085). The job's simple range
  checks, the table of what a formula may set, the panel's words for a
  value left empty and the tab a check opens are read from it, and tests
  hold the help, the panels and docs/jobs.md to it. docs/jobs.md has a new
  table of every setting, *Every operation setting*, written from it. No
  job is read differently and no program changes.
- **Fixed: help that said the wrong thing for a value left empty.** The
  reduced feed radius and distance said the tool's radius, where the run
  takes a twentieth and a fifth of the tool; Top said cutting starts at the
  stock's top, where most strategies start at the part's; Most per lap named
  only adaptive's slot; Maximum ramp stepdown left out the flutes. The help
  for the helix diameter, the lead sizes, Entry, the finishing passes and
  the minimum cutting radius now says what an empty value comes to too.
- **Fixed: the ramp feed left empty was said as "60% of cutting"**, now "60%
  of the cutting feed", and facing's pass extension as "just clear", now
  "the tool's radius", what the run uses.
- **Fixed: a contour with finishing passes showed a Leads row once Leads
  were ticked, which the run does not read, and kept the app redrawing**
  without end. Only a pocket's finishing passes have leads, and only a
  pocket shows them.
- **Fixed: a check on some settings opened the wrong tab.** A profile's
  side, a facing's stock offset and paddings opened Passes, where they are
  on Geometry; a slot's ramp clearance height, a trace's keep-down and
  leads, and a bore's, circular's or thread's lead to centre and a thread's
  helical leads opened Passes, where they are on Linking. Each now opens
  the tab it is on.
- **Help and panel words for drilling, spirals and engraving say what an
  empty value is.** A drill's peck says in one go, or one diameter of the
  tool pecking by depth; its break-through, to the far face; its spot,
  drilled, not spotted (the panel said "no: drilled"); its dwell, none. A
  spiral's centre says the boundary's middle, and an engraving's depth
  0.95 of how deep its flank reaches, in the panel as in the help (the
  panel said "0.95 of the flank's").

- **A V-bit or chamfer mill may keep clear of faces avoided.** A 3D finish
  that avoids faces was refused with one, as a cone grown by a clearance is
  no longer a cone. It is now held as the three shapes it then is, its
  rounded tip, its flank moved out and its rounded rim, each dropped exactly,
  as a setup's fixtures already held it, and CC111 checks it. A group of
  faces machined with stock of its own is refused with a V-bit, in plain
  words, when the job is read, where the run refused it before. No program
  a job could make before changes; a new held job,
  `fixtures/jobs/v-bit-avoid.camcraft`, finishes the 3D test part with a
  V-bit round its dome (decision 0087).
- **Fixed: an engraving's depth, ticked to set it, started at 0.95 of the
  tool's radius, as a 90° V with no tip would go**, whatever the tool. It
  now starts at the depth the run takes where it is left out, 0.95 of how
  deep the flank of the tool chosen reaches: deeper for a narrower V, less
  for one with a flat tip. Before a tool is chosen it starts, as it did, at
  2.85 mm, a 6 mm 90° V's. No program changes.
- **Fixed: a slot's ramp stepdown, left out, was said to be a tenth of the
  tool, and ticking it started it at the whole diameter**, the linker's
  rule for other strategies. A slot ramps by its own rule, a tenth of the
  tool or 0.75 of its flutes where that is less, and the row now says so
  and starts at what it comes to. No program changes.
- **The ramp stepdown of adaptive clearing, 3D or 2D, with slot clearing on
  also says what its slot down an area's middle ramps by**, a third of the
  tool where the ramp stepdown is left out, which it went by and did not
  say. No program changes.
- **The help for optimal load said a tenth of the diameter is a safe
  start**; it now says what a new operation's is: worked out from its
  stepdown and the stock, at most 0.4 of the diameter.
- **Every value an operation's panels show for a setting left out is now
  what the run resolves it to**, read from one place, and the words beside
  it come from beside the rule, so the two cannot part. The session's
  checks and readings (the scorecard, the holder's and the fixtures'
  slack, the plunge check's advice, the bend limit, the preset line) read
  it too, from the run where there is one. Nothing else they show moves.
  No program changes.
- **An operation left out of a run that names no tool is reported with a
  spindle speed of 0** in `camcraft job --json`: with no tool it has
  nothing its run would use. It gave its own spindle speed, if it set one.
  No program changes.
- **In a metal, the app's amber for material left deepens from where the
  check of material left (CC206) begins counting**, two cells of the
  simulation or 0.1 mm over the part, as the command line's picture already
  did; it stayed at its faintest up to 1 mm whatever the stock. The app and
  the picture now colour by one rule, the run's own limit. Wood, boards and
  plastics look as they did. No program changes.
- **Playback stops at the bottom of each hole for a drilling's dwell**, the
  clock running, where it ran through every hole and spent all the pauses
  on the drilling's last move. The time in all is as it was, the run
  report's. The Analyze graphs show each pause as a gap at its hole. No
  program changes.
- **Fixed: after a setup another starts from was changed, the app could
  keep an adaptive clearing's passes in the second setup as they were
  worked out from what the first left before**, and link them again over
  what it leaves now. Adaptive clearing clears only where the material it
  starts from stands, so the clearing could miss material the first setup
  no longer took, or cut air where it now did, until the job was opened
  again: on the two-sided brick, with the top's roughing turned off, the
  bottom's clearing round the brick came out at 84 115 moves where a fresh
  run makes 101 269. Its passes are now worked out again whenever what it
  starts from changes. The command line, which keeps nothing from one time
  it is run to the next, was never affected where it posts for one machine,
  and no posted program from a fresh run changes.
- **Fixed: after an operation with a narrower tool was added to a setup,
  the app kept the operations before it as they were linked over the
  material simulated for the wider tools.** The material is simulated finer
  where a setup has a narrower tool, even one turned off, and a run made
  afresh links its moves over that: what the app showed and posted could
  differ from it by a few moves, and the checks by what the finer material
  shows, until the job was opened again (on the two-sided brick, with a
  0.2 mm tool's operation added to the top, 9 913 moves where a fresh run
  makes 9 911). The operations are now linked again over the finer material
  whenever the grid changes. The command line was never affected, and no
  posted program from a fresh run changes.
- **Fixed: a drill or a spot drill going straight down into a metal read
  its chip as the whole feed, where each lip takes the feed times the sine
  of half its point**, when the hole's centre fell exactly on a simulation
  cell's, as a hole at round figures does. The point's tip was read as a
  flat, as was that of a V-bit or chamfer mill with no flat tip plunged
  straight down. Such a drilling's chips now read 14% thinner at 118° and 29% at
  90°; its cutting force, taken too low from the thicker chip, rises, and
  its power, torque and the note of a cut asking more torque than the
  spindle has (CC251) with it: by about 3.5% for a 118° drill and 8% for a
  90° spot drill. They now agree with the drilling torque a preset is worked
  out from. No program changes.
- **A spot drill read from a tool maker's file comes in as a drill**, its
  tip angle its point, so a drilling can spot with it as it is. It came in
  as a cone, which a drilling does not take, and had to be made a drill by
  hand. A chamfer mill still comes in as a cone.
- **A drill's speed in a metal is checked against a drill's band** (CC253):
  a drill or a spot drill turned faster or slower than published sources
  give a drill of its material in the metal is noted, with the spindle
  speeds inside the band, as an end mill's speed is. Drills were left out
  before. A note never fails a job, and no program changes.
- **A setup posted with an inch profile by 0.19.1 or a build before it
  reads as out of date.** Each built-in post now has a revision, raised
  whenever what it writes changes, and whether an NC program is current
  takes it: the Masso, Centroid (Avid) and CutControl inch profiles are at
  2, as 0.19.1 changed their feed words, so a setup posted with one by any
  build before this is shown as wanting posting again, 0.19.1's among them,
  whose program is written the same again. Every other post is at 1, and
  what was posted with it reads as it did. No program changes.
- **Posting removes the programs of its own it no longer writes.** After a
  tool or an order changed, an NC program writing one file for each tool
  left the old file beside the new, `top-02-T2.nc` beside `top-02-T3.nc`,
  where it could be run by mistake. Now, once the new files are written, a
  file named as the NC program names that setup's files that begins as a
  program camcraft wrote and was not written this time is removed, and the
  log says so; `camcraft job --json` lists them under `removed`. A file named
  alike that camcraft did not write is left, with a warning. No program
  changes.
- **An out-of-date NC program says which operation changed after the job is
  opened again.** When a setup is posted, each operation it writes is
  fingerprinted by itself as well and kept in the job file
  (`posted_operation`), so the app's tip names the operations changed, added,
  taken out or put in another order, or says none of them changed, in a later
  session too. A job posted before says only that the setup changed, as it
  did. A job posted by this build is not read by 0.19.1 or a build before
  it, which know no such key. No program changes.
- **What a setting left out of a job file is worked out to is now worked
  out in one place, and recorded.** A ramp feed of 60% of the cutting feed,
  leads a tenth of the tool, a drill's peck of one diameter, a facing pass
  run on by the tool's radius and every other such rule are gathered into
  one function that resolves an operation with its tool, its job and its
  machine, which the run now reads for the linker, its own steps and every
  strategy. What it gives for each strategy, with a set of reference tools,
  is kept in `crates/camcraft-core/job-resolved/` and held by a test, as the
  defaults of each job format are, so a rule cannot change what job files
  already written cut unnoticed
  ([decision 0085](docs/decisions/0085-an-operation-resolved.md)). No
  program changes.

## 0.19.1 — 2026-12-08

Fixes, the first of them to the app: since 0.19.0 a setup whose tool came
from the System library never finished generating. The rest were found
going back over what went into 0.18.0 and 0.19.0. Programs that change: one
posted in inches by the Masso, Centroid (Avid) or CutControl inch profile,
in its feed words; a drilling whose peck divides its hole's depth, which
loses a wasted peck; a drilling through a hole chamfered or countersunk
underneath with *Break through* set, which now goes through; and a
drilling given a dwell of nothing where the post writes drilling cycles. No
other program moves.

- **Fixed: in the app, a setup never finished generating where a tool had a
  coating or a preset that says what it is for**, as every bit of the System
  library has since 0.19.0. The app kept a run's tools without what decides
  no cut and then held them against the job's tools with it, so such a
  setup read as changed the moment its run began: the run was stopped and
  started again without end, and its operations stayed out of date. Both
  are now read the same way. The command line was not affected, and no
  program changes.
- **Fixed: a hole could be pecked once more than it needed.** Where the
  peck divides the hole's depth but is not exact in binary, a hole 6 mm deep
  at 0.6 mm pecks say, the drilling made an eleventh peck of next to
  nothing (10⁻¹⁵ mm), and with `peck` alone it backed out and fed the
  whole hole back down in the air to make it. It makes ten now. A
  hole of the most pecks allowed, 10,000, could stop short of its bottom; it
  is drilled to it.
- **Fixed: a hole chamfered or countersunk underneath was not taken to go
  through**, so *Break through* left its drill at the foot of the wall
  instead of taking it past. A face that widens out below the wall, a
  chamfer, a countersink or a round on the far face, opens the hole as a
  flat face looking down does.
- **Fixed: a fixture whose model has corners but no triangles** was left out
  of the setup's fixtures without a word, and what each fixture kept an
  operation from cutting could then be told of the wrong one. It is refused,
  as a model with no geometry is.
- **Fixed: a preset worked out at a machine's slowest speed says when the tool
  will not last there.** Where the slowest speed turns the tool faster at its
  edge than any source gives in the metal, as a router's 6 000 rev/min turns a
  6 mm HSS end mill at 113 m/min in mild steel against 37 at most, the comment
  says so.
- **Fixed: a drill is never fed thinner than its edges cut.** A drill's feed
  cut back for the spindle's torque could be rounded down to a whole mm/min
  under the thinnest chip; it is now taken up to it, and the comment says it
  then asks a little more than half the torque. On the MR-1, 44 of the drills
  from 1 to 25 mm change, each by 1 mm/min: a 15 mm HSS drill in mild steel is
  fed at 6 mm/min where it was 5.
- **Fixed: a machine that says its power but no speed to rate it at.** Given a
  `power` and neither `rated_rpm` nor `max_rpm`, the run's power line and a
  preset worked out on the machine now say nothing is held to its torque,
  where the preset said the machine did not say its power.
- **Fixed: the inch posts write feeds to two places.** The Masso, Centroid
  (Avid) and CutControl inch profiles wrote a feed to one place of an inch,
  2.54 mm/min a step, and a slow plunge in metal could be written `F0`. They
  now write two, and a post refuses any cutting feed written `F0` in any
  profile, saying so, rather than writing it. Programs posted with the three
  inch profiles change in their feed words only.
- **Fixed: an operation named with a comma.** The command line's report named
  an operation called "rough, top" as two; it is one.
- **Fixed: a drilling with a dwell of nothing.** Where the post writes
  drilling cycles, a `dwell` of 0 posted a `G82` with `P0`, or a pecked
  hole as plain moves; it posts as a drilling with no dwell does.
- **Fixed: a tool nothing can be worked out for says why.** A drill whose
  point is not between 0° and 180°, or an end mill that cannot take a
  hundredth of a millimetre, gets no worked-out preset, and the reason is
  said.
- **Fixed: a worked-out end mill's comment** says where its chip is the
  thinnest an edge cuts, rather than calling it the sources' least; gives the
  depth it started at where its flutes cut it back; and a chamfer mill's
  preset gives no ramp angle.
- **Fixed: time over the limit where the most is not over it.** The run's
  `over_spindle_s` and `over_bend_s` could give a moment past the spindle's
  torque or the bend limit where the most asked was just under it; they are
  now 0 there.
- **Fixed: a worked-out feed is held to the machine's fastest feed**, its own
  `fastest_feed` or the slower of its X and Y top speeds, and the comment says
  so. No built-in machine's figures change.
- **Fixed: a spot drill's or a ball's plunge asked the power of its whole
  end.** A plunge now asks the power of the part of the end in the cut: a 12.7
  mm spot drill spotting 6.5 mm wide asks what a 6.5 mm drill asks, not nearly
  four times it.
- **Fixed: `camcraft picture` with a height too low to draw in never
  finished.** `--size 1600x190` left no room above the legend and the scale
  bar's loop never ended; lower heights drew the setup turned half round. A
  height that leaves no room is now refused, naming the least at that width
  (254 at 1600), and `--size` says the legend is part of the height.
- **Fixed: a program written with `--profile` was reported under its
  machine's post.** `camcraft job --json` now gives, as each program's
  `post`, the profile it was written with.
- **Fixed: `camcraft compare` ended 0 when the setup it ran failed its
  checks**, though its JSON said it had not passed. It ends 1, its
  comparisons printed or written all the same.
- **Fixed: what the command line can refuse before a run, it now refuses
  before it.** A picture or program to be written into a folder that is not
  there, and an operation `compare` is given that the setup does not have,
  were refused only after the whole run, the first with the system's bare
  sentence; each is refused at once, naming the path or the operations
  there are. An `--operation` that two operations of the setup share is
  refused, naming both, rather than taking the first; `--profile` and
  `--force` given to `job` with neither `--post` nor `--out` are a usage
  error rather than ignored.
- **Fixed: the Tool tab's line for a preset worked out from the material
  read as what the operation was given.** It says what the preset works
  out to now, for the tool, the stock and the machine as they are, and
  where the operation's own spindle speed or feeds differ from that, says
  so.
- **Fixed: a drilling's *Break through* stayed live while *Spot* was set**,
  though spotting does not read it. It is dimmed while spotting, and says
  why when pointed at.
- **Fixed: lengths said in millimetres whatever the units setting**: the
  Add fixture menu's descriptions of a new clamp and post, and the log's
  line when a metal stock sets the job's tolerance.
- **Fixed: a drill's preset card showed rows a drilling does not read**:
  cutting feed, chip load, ramp feed and angle, stepdown, stepover and
  stock to leave. A drill's card shows its spindle speed, surface speed,
  plunge feed and feed per revolution.
- **Fixed: a tool's point angle carried over when its kind changed**, so a
  cone's 90° became a new drill's point angle, which decides how deep a
  hole drilled through and a spot go. A new kind starts from its own angle.
- **Fixed: spindle speed fields that stopped at 60,000 rev/min.** A tool's,
  a preset's and an operation's now take what the machine editor's does,
  up to 200,000.
- **Fixed: an NC program renamed or removed in the app** kept, or left
  behind, whether its last writing failed or was under way; both follow a
  rename and go with a removal, as what it was written from does.
- **Fixed: a preset's steel grade was cleared by looking at it.** Drawing a
  preset that is not for steel, a read-only tool's included, cleared its
  grade each frame; it is cleared where the material is chosen.
- **Fixed: two NC programs writing the same setup shared its fields' state
  in the app**: a file name being typed and whether the operations list was
  open carried from one program to the other.
- **Fixed: the app's machining time and playback did not count a
  drilling's dwell**, though the run's report did. The app's times now
  equal the report's; playback spends a drilling's pauses at the end of
  its last move rather than at each hole's bottom.

## 0.19.0 — 2026-12-07

Speeds and feeds in a metal are worked out from the metal, the tool and the
machine, drilling is made fit for metal, a drilling's dwell is fixed, and
every operation is offered, the untested ones in a group of their own.
Nothing camcraft writes has cut metal yet. Two programs change: a drilling
with a dwell now pauses at each hole's bottom, and a dwell in a Masso
drilling cycle is written in milliseconds; no other program moves.

- **Every operation is offered, the untested ones in a group of their own.**
  The operations not yet gone over closely are no longer hidden behind
  *Show operations not yet reviewed*, which is gone from Settings: they are
  in a last group, *Untested*, in the Add menu and a setup's menu, under the
  names of the groups they come from (2D, 3D, Drilling). The reviewed ones,
  facing, adaptive clearing, the 3D spiral, the grain finish and contour,
  stay where they were. In the tree an untested operation shows a dim
  *untested* after its name, and its panel says to check its program with
  extra care. `camcraft post --strategy`'s help marks them *(untested)*. An
  untested operation runs and posts as before.
- **Speeds and feeds from the stock's material.** A preset can say the
  material it is for, and a new operation takes its tool's preset for the
  stock's material rather than always the first: in a hardwood job the
  System library bits' *Hardwood* preset, where it took *Softwood* before.
  In a metal the tool has no preset for, the app works one out from the
  metal's figures, the tool and the machine: the slowest speed the sources
  give, held to what the spindle turns; a chip on the cautious side at a
  tenth of the tool wide; and a depth held to half the spindle's torque and
  to how far the tool bends. On the MR-1, a 1/4 in four-flute carbide end
  mill in mild steel gets 1,503 rev/min, 170 mm/min, 0.63 mm wide and 1.84
  mm deep, all within the mill's own chart. The operation's Tool tab says
  which preset it took and why, and for one worked out, from what. The tool
  editor can work one out and keep it (*Work out for*), and a new tool made
  while a job in metal is open turns at the metal's speed, not 18,000
  rev/min, so it no longer fails the spindle's speed check (CC118).
- **Tools for metal in the System library**: seventy-one, T24 to T94, solid
  carbide end mills with 2, 3 and 4 flutes, bull nose end mills, HSS
  drills, chamfer mills and HSS and carbide spot drills at 90° and 120°,
  metric and inch, after the router bits, which keep their numbers and
  figures.
- **A tool can say its coating** (*Coating* on the tool editor's General
  tab), for your records; nothing sets a speed or feed from it.
- **Drilling in metal.** A drill with no preset for the stock's metal gets
  one worked out by the revolution, as drill makers chart it, and held to
  half the spindle's torque: on the MR-1 a 6 mm HSS drill in mild steel
  turns at 806 rev/min and feeds 0.113 mm a turn, 91 mm/min. The Tool tab
  and the tool editor show a drill's feed a revolution beside its feed down.
- **Holes pecked by their depth** (*Pecks by depth*): in one go to three
  drill diameters, with short pecks that break the chip to five, out of the
  hole past that, coming back down the hole already drilled at rapid to half
  a millimetre above where it had got to. A new drilling in metal has it on.
- **Holes through are drilled through** (*Break through*): past the far face
  by the drill's point and 1 mm, so the whole diameter comes out; on in a
  new drilling. Where that goes below the stock, the run says so.
- **Spotting** (*Spot*): a drilling can only spot its holes, to a width at
  the top, with a spot drill or a drill. A spot drill read from a tool
  maker's file comes in as a cone, which a drilling does not take: change
  its type to drill to spot with it.
- **Fixed: a drilling's dwell.** A drilling's *Dwell* was lost
  where the drilling is written as moves, as every built-in post writes it:
  it is now a `G4` at each hole's bottom, in every post. And where drilling
  cycles are turned on, a Masso program's dwell was a thousandth as long as
  asked: Masso reads a dwell's `P` in milliseconds and camcraft wrote
  seconds, so half a second was half a millisecond. Masso's two posts now
  write milliseconds, `P500` for half a second, in `G4` and in `G82`.
- **A drilling's run time counts its dwell** at each hole's bottom, in the
  run's report, its log and `--json`. The app's machining time and playback
  do not count it yet.
- **New in the job file**, each left out unless set, so a job from 0.18.0
  reads and posts as it did: a drilling's `peck_by_depth`, `break_through`
  and `spot`; a preset's `material`, `grade`, `worked_out` and `ramp_angle`;
  a tool's `coating`. 0.18.0 does not read a job that has one.
- **New in a post profile**: `dwell_in_milliseconds`, for a control that
  reads a dwell's `P` in milliseconds. A profile of your own for such a
  control must set it.

## 0.18.0 — 2026-12-07

Cutting metal begins: a stock can be steel, aluminium or brass, a machine
says what its spindle can do, and a cut in a metal is measured against both.
It is a first part, not the whole: speeds and feeds are not yet worked out
from the material, so a tool's speed is still the one it is given, and the
new post has not been run on its machine. Fixtures, the post on the machine,
and results as JSON are the rest of the release.

- **A stock can be a metal.** A stock's material may be `steel`,
  `aluminium` (wrought) or `brass`, and a steel a `grade`: `mild`,
  `alloy-annealed`, `alloy-pre-hardened` or `tool-annealed`, mild where not
  said. A metal takes no species, density or grain. Its chips are held to a
  window of its own, for its grade and for what the tool is made of (carbide
  where the tool does not say), from published figures gathered in decision
  0083; the chips line, CC238 and CC239 say a metal and a tool in their own
  words, and say what was taken where the stock or the tool does not say.
  The Material card lists the kinds under wood, boards, plastics and metals,
  with a Grade row for a steel. Speeds and feeds worked out from the
  material, and holes in metal, come later. No program changes.
- **A machine can say what its spindle does.** In the machine library, a
  new *Spindle* tab gives its slowest and fastest speed, its power and the
  speed from which it has all of it (with the torque they give), whether it
  turns backwards too, the coolant the machine has, and whether it should
  rough conventional, its screws having play; what the spindle takes a tool
  in moves there from *General*. Each is left *not said* until given. In the
  job file they are `min_rpm`, `max_rpm`, `power`, `rated_rpm`, `reverses`,
  `coolant` and `rough_conventional`. A machine written before reads as it
  did. The *Motion* tab now edits the machine's fastest feed too, which
  only the file could say before.
- **A program asking what the spindle cannot do fails its checks.** A
  spindle speed outside the speeds the machine turns at fails (CC118), and
  so does a tool turning counter-clockwise on a spindle that cannot
  reverse (CC119); a tool asking for coolant the machine does not have is
  noted (CC250). Each says what to change, and none is checked on a machine
  that does not say.
- **Three mills among the System machines.** The Langmuir MR-1, a small
  gantry mill for steel, with its maker's figures: 0 to 8 000 rev/min,
  2.5 kW, no reverse, flood coolant, ER20, posting for its own control
  (`cutcontrol`). And a benchtop mill and a machining centre, starting
  points to put your own machine's figures into.
  Each starts a machine's Spindle tab too (**Start from…**).
- **A cut in a metal says what it asks of the spindle and the tool.** For
  each move, the power and torque it asks, from the metal's cutting force
  and the mean chip over its arc, and how far it bends the tool at the tip,
  the tool taken as a cantilever of its stick-out. The run's log says each
  operation's most and typical power, its share of the spindle's torque and
  the most bend; the JSON report has them under `load.chips.power`; the app
  shows a *power* and a *bend* row under the playhead and a power figure and
  graph on the Analyze tab, the spindle's power dashed across it. Three
  notes, which never fail a job: a cut asking more torque than the spindle
  has at its speed (CC251), a tool bent more than 0.025 mm in a pass that
  leaves stock or the job's tolerance in one that cuts to the part (CC252,
  a limit of camcraft's own), and a spindle speed whose surface speed is
  outside what the metal wants, with the speeds that are inside it (CC253).
  A job in wood, a board or a plastic is given none of this and reads as
  before. No program changes.
- **What the app makes in a metal stock starts as the metal wants.** A new
  operation enters by helix, or by ramp where it has no helix, no steeper
  than the metal's ramp angle; roughing leaves 0.2 mm, and cuts conventional
  where the machine says to rough so (facing too); a new job of metal, or a
  stock made a metal before the job has operations, takes a tolerance of
  0.01 mm. The app says where a default is the metal's, and writes each into
  the job, so a file means what it says whatever its stock. Material left
  (CC206) is counted in a metal from 0.1 mm, or two simulation cells where
  they are coarser, rather than 1 mm.
- **A tool can say it does not cut at its centre** (*Centre cutting* in the
  tool editor, `centre_cutting = false`), and a run that takes it straight
  down into material fails (CC120), saying where, how deep and to enter by
  helix or ramp. Into air or a hole cut before is fine.
- **Coolant the metal does not want is noted** (CC254): flood or mist on a
  carbide tool in steel, aluminium cut dry, each with the reason. The
  program runs as written. None of this changes a program a job already
  makes.
- **Finishing passes on contour finishing**, as a 2D pocket has: passes a
  stepover apart stepping in to the walls at each level, the last at the
  finishing feed, and cut twice for a spring pass where asked. Off unless
  asked for. The 2D profile has them too, for when it is offered.
- **One file for each tool.** An NC program's *Programs* can be *One for
  each tool* (`files = "per-tool"` in the job file): a file for each run of
  operations, one after another in the setup, that cut with one tool, named
  `top-01-T1`, `top-02-T2` and so on in the order they are cut. The
  operations keep their order: a tool used again later gets a file of its own
  again. Each file is a whole program, from the spindle starting to the
  spindle and coolant off and the tool raised. It is for a machine whose
  tools are changed and zeroed by hand between programs. The panel lists the
  names under *Writes*, and `camcraft job --post` and its JSON report follow.
- **A post for the MR-1's own control, CutControl** (`cutcontrol`,
  `cutcontrol-inch`), not yet run on the machine. The control has no tool
  change, so a program says in a comment which tool to fit and zero, and one
  file holding two tools is refused before anything is written, the app
  saying so before Post is pressed: write one file for each tool or for each
  operation. Helices are written as straight moves within 0.002 mm until the
  control is seen to cut them; there are no canned cycles, no length offsets
  and no `M30`, which the control was reported not to take. Its file lists
  what is still to be confirmed at the machine. No other post's programs
  change.
- **A machine is made in the machine library, not from a job.** Beside a
  machine of the job's own, or one no longer in the library, an NC program's
  panel had *Add to machine library*, which copied the job's machine there.
  It now has *Open machine library*: a machine is made there and then chosen
  on the panel, after which the job follows it. No program changes.
- **An NC program's panel reads at a glance.** Under its name, where it
  stands in a sentence saying why, with Post and Show in folder, and, where
  Post cannot write it, the reason said under it rather than only on hover.
  Then three cards: *Machine*, the machine and its post processor, shown
  read-only and named so, with where the machine stands against the machine
  library; *Files*, the folder, cut in the middle where it is long, one
  program for each setup, each operation or each tool, the names of the files Post
  writes, and posting automatically; and *Setups*, each setup ticked or not,
  its operations listed only where not all are written. The dot beside an NC
  program in the tree says its state in the panel's words. A long machine name,
  folder or file name no longer widens the panel. Nothing an NC program
  writes, nor the job file, changes.
- **A setup can list its fixtures.** In the job file, `[[setup.fixture]]`
  names a clamp, screw, fence, vise or jig standing on the table while the
  setup is cut: a box or a cylinder by its size, where its middle is against
  the stock or at a work coordinate, and how high it stands, or one of the
  job's models where it is, each with a clearance, 5 mm when left out. The
  job reads and checks it, refusing a fixture without a name or with
  another's, a size that is not above zero, a top measured from the
  selection or not above the table, and a model that is one of the setup's
  parts, built into its stock or laid by a sheet, each saying what to do. A
  changed fixture puts the setup's run and its NC programs out of date; a
  model removed takes its fixtures with it, and the log says which. Jobs
  without fixtures are read and cut as before.
- **A program that comes within a fixture's clearance fails its checks.**
  CC117, a new check run only where a setup has fixtures, holds every move
  of every program, rapids, links, leads, plunges and cuts, to keeping the
  tool, its shank, its holder and the spindle's nose each fixture's
  clearance away, less the tolerance, asked exactly along each move; and
  the first move and the last, which the machine goes across to and from at
  their height, no lower than every fixture's top and its clearance. It
  names the fixture, the first move that comes within its clearance, where,
  and how far inside. A job with a clamp in the way fails and is not
  posted. Jobs without fixtures are checked and posted as before.
- **The moves between cuts keep clear of a setup's fixtures.** A link goes
  across over any fixture in its way, at its top and clearance, even above
  the operation's clearance height; a link that would stay down, a lead, a
  helix or a ramp that would come within a fixture's clearance is not made,
  and the tool lifts instead. Each program comes to its first cut, leaves
  its last and changes tools no lower than every fixture's top and
  clearance, and a drilling cycle crosses between holes there too. Nothing
  knows yet how high the machine can lift. A lift a fixture forced is not
  noted as one that could have stayed down, by CC243 or by the Analyze
  tab. Jobs without fixtures post exactly as before.
- **The clearings go round a setup's fixtures.** Adaptive clearing, pocket
  clearing, contour, ramp and flat finishing, a 2D pocket and 2D adaptive
  clearing plan their passes round each fixture: at each level the tool, its
  shank, holder and the spindle's nose keep the fixture's clearance, so a
  clamp reaching over the stock, a screw in a pocket, a tall clamp only the
  holder would meet and a vise's jaws are each cut round rather than failing
  CC117. What is left beside a fixture is only what the tool cannot reach.
  No finishing pass is laid along a fixture: contour and ramp leave out
  what is within a clearance, and a 2D pocket's finishing passes follow only
  its walls. Jobs without fixtures post exactly as before.
- **Every other operation is cut short of a setup's fixtures, and what they
  left is said.** Profile, facing, trace, a chamfer along an edge, and the
  parallel, scallop, pencil, 3D spiral, grain, spiral, radial, morphed
  spiral, project and morph finishes leave out what of their passes would
  come within a fixture's clearance, asked exactly as CC117 asks it, and
  join what is left as they join any pass cut short, the pieces of a pass
  on one side of a fixture cut one after another and linked beside it
  before the tool lifts over to the other side; drilling, bore,
  circular, thread, slot, engraving and a chamfer round a hole leave out a
  hole or feature they cannot cut whole, and cut the rest. A new note,
  CC249, says for each operation a fixture changed which fixtures, how many
  millimetres of passes were left out, which holes or features were not cut
  and where, and which fixtures a clearing went round; what is left stands
  in the simulation and in CC206. A job with a clamp where its toolpath cuts
  no longer fails CC117 for it. `camcraft picture` draws a setup's fixtures
  and their clearances (`--show fixtures`, shown unless `--show` says
  otherwise where the setup has some); its retracts are now brown, apart
  from a fixture's violet, and its lines two pixels wide at the default
  size, so every row of a facing still shows when the picture is seen at
  half its size. A new held job,
  `fixtures/jobs/clamped.camcraft`, cuts the basic operations' block held by
  a strap clamp, a screw and a vise. Jobs without fixtures post exactly as
  before.
- **Fixtures in the app.** A setup's Parts tab lists its fixtures under its
  models and stock, a card each: add a box clamp, a round post or one of
  the job's models, then set its size, where its middle stands against the
  stock or at a work coordinate, how high it stands and its clearance, or
  click **Pick on the stock** and click where it goes. Under an offset from
  a side, words say where it puts the fixture's middle: outside the stock,
  over it, or on its side. Each is drawn solid in a colour of its own with
  its clearance outlined round it, in the setup and in playback, with a
  *fixtures* box in the Show panel to hide them; the card under the pointer
  lights its fixture in the amber of picked faces. Adding, changing, copying
  and removing a fixture are each one step to undo, named for it, and make
  the setup again.
- **The post is the machine's.** The post processor a program is written
  with is the controller's, and the controller is the machine's, so a
  machine now says its post (`post` under `[machines.<name>]`, in a job and
  in the machine library), and an NC program says only which machine it is
  cut on: it no longer has a post of its own, and must name a machine. In
  the app the NC program's panel shows its machine's post beside the
  machine, and the post is set on the machine's *General* tab in the machine
  library, a built-in one or *File…* for a profile of your own, kept best in
  the library's folder; every NC program on that machine follows it, and
  goes out of date, and no other. A new job has one machine, *My machine*,
  posting for Masso, and its NC program on it. A job file is now format 3:
  one from before is read as it was, each NC program's post given to its
  machine, a machine the job gains, named after the post, for an NC program
  that named none, and a copy of a machine, named after both, where two NC
  programs on one machine posted differently; every program posts byte for
  byte as before, and one recorded as posted stays green, but for one put on
  a copy of its machine, which goes amber once. Machines in the machine
  library from before post for Masso, as do the System machines, but for the
  MR-1, which posts for its own control. A machine
  library or job file with `post` on a machine cannot be read by 0.17.0 or
  earlier, which refuse a key they do not know. No program changes.
  ([decision 0081](docs/decisions/0081-the-post-is-the-machines.md))
- **Results as JSON, and pictures without a window.** `camcraft job`,
  `post` and `compare` take `--json`: what the run found goes to standard
  output as one JSON document, every check with its code, level and the move
  it is at, every operation's lengths, times, lifts, entries and material
  removed (and with `--chips` what its tool met), and every NC program
  written or why not; an error is a document too. The log goes on to
  standard error as before, and the exit status is unchanged. A new command,
  `camcraft picture`, draws a setup as a PNG with no window and no graphics
  card: the material as the run left it, yellow where it is left over the
  part and magenta where it is cut into it, the paths coloured by what
  each move does, the part and the stock's box, from above, a side, the
  front right corner or underneath, with a legend and a scale bar.
  docs/command-line.md says every key and every colour. No program changes.

## 0.17.0 — 2026-12-06

- **Contour is offered.** Contour, the 3D operation that goes round the
  part's walls level by level, is in the 3D menu without *Show operations
  not yet reviewed* turned on, with adaptive clearing, the 3D spiral, the
  grain finish and facing. No program changes.
- **A setup can start from what another setup left.** In the job file, a
  setup that sets `starts_from` to another setup's name, a bottom turned
  over after the top, now runs from the block as that setup left it: its
  simulation, its playback and its checks see the pockets and the outside
  cut the top made, rather than a fresh block. The setups it starts from run
  first, from the command line too, even when only the later one is asked
  for, and only what was asked for is written. If a setup it starts from
  did not pass its checks, the later one fails a new check, CC116, and is
  not posted. Before, a run refused such a setup. In the app, a setup's
  panel sets it under **Starts from**, offering only the setups it can
  start from; such a setup is generated after them, says in the tree what
  it waits for, is made again when one of them changes, and plays back
  from what they left. A setup that starts from one with none of its
  operations turned on is refused, in the app and on the command line,
  saying that one has nothing to generate, so there is nothing to start
  from; it is never run from a fresh block in its place. Toolpaths other
  than pocket and adaptive clearing (below) do not yet avoid the air the
  other side already cut: on the new two-sided fixture, the lego brick, the
  two sides meet only where the bottom's cut-out goes half a millimetre into
  the top's cut, 842 mm³ the simulation now counts as air, and that pass is
  planned as before. Jobs that do not set the key post the same programs as
  before.
- **What reads the material counts what stands, not the air under a top.**
  In a setup that starts from what another left, pocket clearing and
  adaptive clearing clear a level only where material stands between it and
  the level above it, so they no longer cut levels of air under a pocket or
  through a hole the other side made, nor run rings round a wall a cell
  thick that the material showed standing just past the block's edge where
  the other side had cut the edge away. The cut analysis reads each cut's
  depth, and so its chip and load, from the material above the tool's tip,
  and the skin left on the part, `camcraft compare` and the held programs'
  figures count only material. Jobs that do not set `starts_from` post the
  same programs as before.
- **The material is drawn with what lies beneath its tops.** Where a setup
  starts from what another left, the stock in the viewport and in playback
  is drawn with what that setup cut from the other side, wherever it can be
  seen: through holes and openings, along the sides, and from beneath. A
  pocket seen from below is shaded as a pocket. The carried block stands on
  its own bottom, so from straight beneath it shows all the other side cut:
  the millimetre of material the simulation lays under every block, so that
  a cut through reads as through, is not carried. Where a column of the
  stock has more than two hollows one above another, those above the lowest
  two are drawn filled in, and the playback panel says how many columns that
  is. The simulation itself keeps them all.

## 0.16.1 — 2026-12-05

- **A STEP file written with spaces inside its entities imports.** The
  standard lets a file put spaces between any two words or brackets, and
  some modellers write every entity so, as `SI_UNIT ( .MILLI., .METRE. )`.
  camcraft reads each STEP file's text itself, apart from the kernel, to
  check the mesh against it, and that reading looked for a name and its
  bracket side by side: it refused such a file for a length unit it did not
  recognise, and would have missed the accuracy the file states and an
  assembly's placements written as a complex entity. It now drops the
  spaces between words before it reads, keeping those inside strings; a
  user's part it refused imports, all 12 of its faces meshed and checked.
  No program changes.

## 0.16.0 — 2026-12-04

- **From one part to another the tool crosses at the retract height.** With
  the default, minimum retraction, a link went across 2 mm over the material
  whatever it joined, so on a sheet, or with two parts side by side, the tool
  crossed from one part to the next just over the stock, where a clamp may
  stand that the job knows nothing of: on a user's two bowls the roughing
  crossed between them 24 times 2 mm over the stock, and the 3D spiral once
  half a millimetre over the stock's top. Now, in every operation, a link
  from a cut over one part to a cut over another lifts and crosses at the
  retract height; the parts are the separate pieces of the setup seen from
  above, each place belonging to the nearest. Links within one part, and a
  full retraction, are as they were, and a job of one part posts the same
  program. Jobs of several parts post another: the sheet example's five
  programs, 1.7 s longer in all by a model of a hobby router, and the user's
  bowls 1.7 s in 72 minutes.
- **Facing at an angle with a short pass extension leaves nothing uncut.**
  A pass at an angle cuts a strip whose far side runs on past where the
  pass's own line leaves the faced area; with an extension shorter than the
  tool's radius, the first and last pass of each level, and every pass cut
  one way, ended before the tool had reached all of it, and left small
  patches at the edges (on a 110 × 70 mm area, a 6 mm flat at 20° cut one
  way with no extension left 4.4 mm², a point 3.3 mm from any cut). Every
  end of every pass now runs on at least as far as its strip needs. Facings
  at an angle with an extension under the radius post another program;
  with the extension of a new facing, half the tool and the tolerance,
  nothing changes.
- **Facing both ways at an angle turns no further off the stock than the
  pass extension.** At an angle the half circle between passes made the
  shorter of two passes run on to be level with the longer, and stood up to
  2 mm further off the stock than asked, in air at the cutting feed (5.1 mm
  at 30° against 3.05). Where the two passes end at different places the
  turn is now an arc out of the one, a straight along the extension and an
  arc into the other: on the same area it is 3.05 mm off on every side at
  20°, 30° and 45°, the path 2 to 3% shorter and the predicted time 2 s
  less. Along X or Y the turn is the half circle it was, and the program the
  same. The turns at an angle are tighter, and the tool is engaged up to
  3° more at their ends ([decision 0076](docs/decisions/0076-facing-turns-along-a-half-circle.md)).
  Facings at an angle cut both ways post another program.
- **The note of material left above the part says where.** CC206 counted
  columns of the simulator's grid and said nowhere; it now says how much in
  square millimetres and, for the four largest places, each one's area,
  the X and Y it lies between and how tall. A facing held on all four sides
  shows the fillet in each corner of the part, each at its corner. No
  program changes.
- **The note of material left over no longer counts the top of a steep wall
  as material left on its face.** The check of the simulated material (CC206,
  and the app's colour for material left above the part) read each column
  straight down, so a column straddling the sharp top of a steep wall, holding
  the wall's height, counted as millimetres of material left above the face
  below it, which the cutter had in fact reached: on a user's two bowls 51
  columns, up to 6.3 mm, every one such a column. Beside a steep wall it now
  measures from the highest the part comes within the check's reach across, as
  the gouge check already did the other way; on flat and gentle ground, and
  for anything wider than that reach, it counts as before. What it no longer
  counts is material within that reach of a steep face, as at the top of a
  wall or in a fillet at its foot. Every held job's note finds less (the
  rail jig's a fifth less); the user's job has none. No program changes.

- **A job has variables, and its own unit for a formula's numbers.** Under
  `[variables]` a job names numbers or formulas, `stock_height = 1.5`,
  `depth = "(stock_height - 1.2) / 2"`, and every formula of the job reads
  them by name. A stock's size and placing, a sheet's settings, a model's box
  and where it is put, and a setup's work zero can now be worked out from a
  formula too, as an operation's settings could. A number in a formula without
  a unit is in the job's unit, `unit = "inch"` or millimetres where the job
  does not say, so every formula already written means what it meant. A loop
  of variables, or one read that cannot be worked out, is said, and stops the
  setups that use it. An operation's formulas that need nothing of the tool
  are worked out before one is chosen. The command line works them all out
  when it reads a job, so a variable changed in the file takes effect. No
  program changes.
- **The tree fits its rows.** The left column's tree was about 300 points
  tall whatever was in it: a job with a few setups had its NC programs below
  the fold, while a small job left a tall empty tree. Now it is as tall as its
  rows need, up to six tenths of the column, and scrolls past that; the
  divider under it drags to set how far it may reach, and where it was
  dragged to is remembered between sessions, as the panels' widths are.
- **Opening a job or adding a model no longer asks the disk from the
  window.** Each model's file was looked up on disk from the window's own
  thread, once per path, to tell two names of one file apart; a network share
  that was asleep could hold the window up while it woke. The name alone now
  says which file it is, as Windows itself reads it (a folder named in
  another case, `..`, `\\?\` before it), and so does the check that a job is
  open already; on Windows a model added to a saved job is named from the
  job's folder the same way. No program changes.
- **A setup cut on two machines is worked out once.** Since NC programs, a
  setup written for two machines was generated twice over, every operation
  worked out again for the second, though a machine changes an operation's
  moves only where its Shaft and Holder keeps the shank and holder clear or
  adaptive feeds from the cut. Now the second machine's run keeps every
  operation the machine cannot change from the first's, and reads it anew:
  what the shank, holder and spindle nose meet, the times and the chips on
  that machine, and its own checks. Only an operation the machine can change,
  and those after it, are worked out for each. A machine edited is followed
  the same way. The app makes one machine's run at a time where they share,
  the one shown first; the command line does the same. On the rail jig the
  second machine's run took under a second where it holds the tool as the
  first does, and about two thirds of its time where its spindle nose is
  another, whose sweep along the paths is most of the work. No program
  changes.
  ([decision 0075](docs/decisions/0075-nc-programs.md), amended)
- **Turning a stock's grain lays a grain finish again.** A change to what a
  stock is made of was taken to move no path, so a grain finish made again
  after its stock's grain was turned kept its lines along the old grain. Now
  the grain finish, and every operation after it, is worked out again when
  the grain changes; every other operation is kept and read anew, as before.
  ([decision 0061](docs/decisions/0061-what-the-stock-is-made-of.md), amended)
- **Variables in the app, and a formula typed into any number field.** The
  tree's first root is Variables: each one with what it comes to, red where
  it cannot be worked out. Selected, they are a table to edit in place, name,
  number or formula, what it comes to and a way to delete it; a rename
  carries into every formula that reads it, and deleting one that formulas
  read asks first, naming them. Typing `stock_height - 6mm` into any number
  field of a stock, a sheet, a model, a setup or an operation keeps it as
  that setting's formula; plain arithmetic is still a number, and a number
  typed over a formula ends it. A formula that cannot be worked out is red on
  its field and on its thing in the tree, and its setup says why it will not
  generate. The job's panel has the job's unit; a new job takes the unit the
  app shows. No program changes.
- **The documents are up to date, and say that programs have been cut on a
  machine.** Since 2026-12-01 the owner has cut wood with camcraft's programs
  on his own hobby router, which has a Masso controller; the README, the
  disclaimer and the progress page now say so, and no more, and keep the
  use-at-your-own-risk warning in full. Statements the NC programs, facing's
  padding and the 3D spiral for each part had made stale are corrected. No
  program changes.
- **A job follows its tool and machine libraries.** A tool picked for an
  operation, or a machine for an NC program, used to be copied into the job,
  and nothing changed in the library ever reached it: a tool's stickout made
  longer in the tool library left the job's holder check where it was. Now
  the job's copy follows the library's tool or machine, every field, its tool
  number too: an edit there, once finished, reaches every open job at once,
  and a job opened later takes the library's as it is then. The operations
  using a tool changed so are generated and checked again, and their NC
  programs go amber; the job's log says what changed, and the job wants
  saving. It is no edit to undo, and no undo brings the old copy back. A tool
  renamed or moved to another folder is still followed, by an id the library
  and the job keep (`id` in the file); a job from before is linked by name as
  it is opened, which changes nothing cut: no operation goes out of date and a
  program posted before stays green. A copy whose tool is gone from the
  library keeps what it had, and its panel says so. The command line reads no
  library and runs a job file as it is. Renumber, for a tool from the library,
  renumbers the library's tool. A file with `id` cannot be read by 0.15.0.
  ([decision 0077](docs/decisions/0077-jobs-follow-their-libraries.md))
- **A machine is edited in the machine library only.** The NC program's
  panel no longer has a *Motion* card: how a machine moves is set on its
  *Motion* tab in the machine library, which the job follows. The panel says
  whether its machine follows the library, with *Show in machine library*, or
  *Add to machine library* for a machine of the job's own. An operation's Tool
  tab says the same of its tool, with *Show in tool library*. No program
  changes.
- **The NC program dots no longer read files, so a slow network drive no
  longer freezes the window.** Whether an NC program is current was worked out
  again every two seconds, each model file asked about, and read again where it
  had changed, on the window's own thread: on a slow network share the window
  froze, and on one asleep or gone it hung. Now each model counts as its file
  was when it was loaded, read once, by the worker that loads it, and a
  machine profile file as the worker read it when it was first named or last
  posted with; nothing is read to work the dot out, and nothing is watched.
  A model file replaced on disk while its job is open changes no dot until the
  job is opened again, when the model is loaded again and its toolpaths follow
  it. Until a model has loaded, or where it failed to load, the dot is a faint
  hollow one, *not known yet*, saying which model, and an NC program that posts
  by itself waits. What posting records is of the models as they were loaded
  and the profile as it was read to write the programs, in the app and from
  `camcraft job --post`; it is the same as before for files unchanged, so a
  job posted and unchanged stays green. No program changes.

## 0.15.0 — 2026-12-03

- **The work zero is easier to find in the view.** Its three axes are drawn
  three times as wide as a path, with a square where they meet and a line of
  the view's ground either side, so they stand apart from the paths and the
  stock's edges they cross; and faintly where the part or the material is in
  front of them, as picks are, so a zero at a corner of the stock is seen from
  any side. No program changes.
- **The grain's lines stay under the part.** Drawn on the stock's underside,
  they showed through a part's floor where it was a few millimetres over
  them: every line in the view is drawn a little towards the eye so the
  surface it lies on cannot hide it, and seen from an eye that little is about
  a fiftieth of the way. The grain is now drawn a thousandth of the way,
  enough to win over the underside it lies on. No program changes.
- **A stock's panel says how large the models are.** A sheet's parts each
  have their model's size under their name, X by Y by Z, one copy's; a box
  has its own size and the size of the models it is around or placed against
  above its corners. No program changes.
- **NC programs: what is a machine's is kept apart from what is cut.** A job
  has NC programs (`[[output]]` in the job file), one for each machine it is
  cut on: each says its post, its machine, the work offset each setup is cut
  at there, the folder its files go into and how they are named (one for each
  setup or one for each operation, after a name of its own for each setup),
  and which setups, and which of their operations, it writes. A setup no
  longer has a post, work offset, programs or machine of its own: it can be
  cut on any machine, and is generated once for each machine among the NC
  programs that write it, since the machine can change the moves (a spindle
  nose kept off the part, feeds from the cut capped by the machine). The job
  file is format 2; a file of format 1 is read as before, each setup's post,
  work offset, programs and machine becoming an NC program, so every program
  it posted is posted again under the same name, byte for byte, and it is
  saved in format 2. `camcraft job --post` writes each NC program into its own
  folder and records in the job file what it wrote, so whether its programs
  are still what the job makes is known whenever the job is opened; `--out
  DIR` writes them all into one folder and records nothing; `--output NAME`
  keeps to one NC program. In the app, the tree's Outputs group holds them:
  each with a dot, green once output and still what the job makes, amber once
  the job has changed since, grey before it is output, saying under the
  pointer what changed; a panel for its post, machine, folder, programs,
  posting by itself, and the setups it writes, each with its work offset,
  file name (`_` allowed) and operations; and Post, which writes its programs
  into its folder and records them, so the dot is still green tomorrow. A
  setup cut on two machines is generated for each, and the view shows the
  selected NC program's. The tree has no row for the job any more: a click on
  its empty space shows the job's panel. The setup's Post tab and the Setup
  menu's Post… and Post all… are gone
  ([decision 0075](docs/decisions/0075-nc-programs.md)).
- **Facing can be padded on each side.** A Face operation's Geometry tab has
  *Left*, *Right*, *Front* and *Back padding* under the stock offset: how
  much more past that side of the stock is faced, or, negative, how much of
  that side is left standing, as beside a fence or a clamp: the cutter goes
  to it and no further, the passes stopping a radius short of it and the
  edge cut clean along it, a corner between two such sides keeping a fillet
  of the tool's radius. Each can be a formula, as the stock offset can. Padding that leaves nothing to face is
  refused, saying which sides. In a job file they are `padding_left`,
  `padding_right`, `padding_front` and `padding_back`, nought unless given,
  so every job already saved faces what it did
  ([decision 0076](docs/decisions/0076-facing-turns-along-a-half-circle.md)).
- **Facing both ways turns along a half circle.** At the end of each pass
  the tool used to step straight across to the next, two square corners; it
  now turns into the next pass along a half circle, at the cutting feed,
  whose farthest point is the pass extension off the area, so the passes end
  half their spacing short of it. At an angle a pass is never ended before
  the tool has reached all of the strip it cuts, so nothing is left uncut. The first
  pass of a level still starts, and its last ends, the full extension off,
  and climb and conventional facing are as they were. A job with a facing
  cut both ways posts a new program for it
  ([decision 0076](docs/decisions/0076-facing-turns-along-a-half-circle.md)).
- **A 3D spiral over several parts cuts a spiral for each.** Where the ground
  above the Bottom is in separate pieces, as two copies of a part on an
  arranged sheet, two models in one setup or two bosses on one part, the 3D
  spiral refused (*… do not make one chain, each inside the next: there is
  more than one disc*). Each piece is now cut as its own spiral, exactly as
  it would be alone, the one nearest the area's front-left corner first and
  then each next the nearest, linked one to the next. Its warnings and
  checks (CC227 to CC231, CC234, CC235) say which spiral they are of,
  "spiral 2 of 2: …", where there is more than one. Parts nearer than the
  tool's diameter, whose ground is one piece round both, are still refused.
  A job whose ground is one piece posts exactly what it did
  ([decision 0051](docs/decisions/0051-one-spiral-that-follows-the-edges.md)).
- **A setup can be posted as one program.** An NC program's Programs (`files`
  in the job file) is *One for each setup*: one file named for the setup,
  every operation in it in order, the tool changed inside it where the next
  operation's tool is another; or *One for each operation*, as before. A job
  made new in the app is one for each setup; a job file that does not say is
  one for each operation, so every job already saved posts exactly what it
  did. Between two operations the tool
  always goes straight up clear of everything first, even when the tool
  stays the same; then, for another tool, the spindle stops, the tool is
  changed, and the work offset and spindle are set, as at the start of every
  program; for the same tool the spindle keeps turning, its speed set again
  only where it differs. The one program is read back and checked as each
  operation's own program is, each operation against its own path, and a
  test holds every example job's operations in it to their own programs,
  move for move. Every built-in post writes it
  ([decision 0074](docs/decisions/0074-one-program-for-a-setup.md)).
- **Masso block numbers stay within five digits.** After `N99995` the
  numbering starts again from `N10`; before, a long program numbered on (a
  user's part as one program reached `N129285`, the example's roughing
  `N1524760`). Only the block
  numbers past the first `N99995` change: the example job's two programs,
  roughing and finish, are the held programs that reach it. Other profiles
  are as they were; a profile of your own can say the same with
  `numbering.highest`.
- **No block that moves nothing.** A straight move to where the tool already
  was, as rounding leaves after some arcs, was written as a block with a
  motion word and perhaps a feed but no axis (`N65 G1 F1270.`): fifteen of
  them in the roughing of a user's part. Such a move now writes no block;
  the next block that moves says its own motion and feed. What every program
  does, read back, is the same; seven of the held programs lose 1 to 18
  such lines each.
- **What adaptive clearing leaves is said honestly, and a level cut short
  fails.** A piece left no thicker than the radial stock the operation is to
  leave (and never less than the job's tolerance) is the finish's to take
  anyway: CC248 now tells such pieces apart, how many and how much, and does
  not count them as left, and the scorecard's "complete" follows. With no
  stock to leave nothing changes. On a user's bowl and a user's part, each
  read incomplete for a crumb within the stock, they now read complete. A
  level that ends on a bound on its work (50,000 passes, 20,000,000 steps,
  or 64 passes in a row that cut nothing) now fails the job's checks, CC115,
  with how much it left and where: such a program is not to be run. 0.14.0
  ran one level of a user's part to the pass cap, left a band 12 mm wide and
  said all checks passed; no part measured here reaches a bound now. No path
  or feed changes
  ([decision 0066](docs/decisions/0066-adaptive-clearing-without-hacks.md),
  amended).
- **Adaptive clearing feeds a cut that takes more than the load slower.**
  Each cutting move of a pass, and of a way along material narrower than the
  tool, is read as it is made for the width it takes along itself, the area
  it newly takes out of the material over its length; where that is more
  than the load, its feed is the feed you set by the load over that width,
  so it removes no more a minute than a pass at the load. It is always on,
  only ever lowers a feed, and needs no setting or machine; the path is the
  same, only feed words change. On a made-up part with two bites over the
  limit, both are now fed at half the feed and no longer cut faster than the
  set cut; on a user's part the hardest stretch went from 2.2 times the set
  cut's removal a minute to 0.78. The lowest feed in any program measured is
  a fifth of the feed set, on a stretch of 0.03 mm at a pocket's corner.
  Over every test part, the held jobs and a user's bowl and part, the time
  on the owner's machine model grows 1.0%, most of it on a part cut at a
  fortieth of the tool, whose passes took 0.175 mm where the load is 0.15
  and are now held to it (17% longer); programs grow up to 28%. Entries are
  held by their depth a lap already, and the ways a pass is stayed down to
  by are not read. The held dish, grain dish, 3D test part and slotted job
  post new feeds, their hashes recorded anew
  ([decision 0070](docs/decisions/0070-feed-from-the-cut.md), amended).

- **Adaptive clearing can feed thin cuts faster, to try.** With
  `feed_from_cut = true` on an adaptive operation (off by default; not yet
  in the app), each cutting move narrower than the load is fed faster, as
  far as brings the chip each tooth takes back to what a pass at the load
  takes at the feed you set, and no further, and no faster than the
  machine's top speed where the setup's machine says how it moves. Entries,
  slots, links, moves through air and anything as wide as the load or wider
  stay at the feed set, and nothing is slowed; the path is the same. On the
  owner's router, as its run-time simulator times it, a user's bowl's
  roughing is 10.8% faster and the made-up parts up to 10.2%, most 0% to 3%;
  each raised move carries its own feed word, so programs are longer (the
  bowl's by 12%). It needs the setup's machine to say how it moves: without
  one every feed is as set, and the run says so. Where a pass is stayed down
  to across what is already cleared, the stretch of the way that camcraft's
  record of the material vouches is clear of everything, the part included,
  goes at the machine's fastest feed, which a machine may now limit with
  `fastest_feed` (a machine that jolts at its top speed lowers it); no move
  fed so met material when the cut was simulated again on every test part,
  a few seconds saved on most and 70 s on the largest. Nothing has been cut
  with it yet. The scorecard now also gives each operation's chip against
  what a pass at the load takes
  ([decision 0070](docs/decisions/0070-feed-from-the-cut.md)).
- **Adaptive clearing cannot start the same pass for ever.** A pass that
  takes no more than the record's tolerance, the sliver over the length it
  went engaged, now gives up its start as a pass that cut nothing does, so
  the level does not start it again. Steerings tried and rejected ran a
  level to its cap on passes by starting one such pass over and over; on
  today's steering it arises once over every proof part, a user's bowl and
  the held jobs: one pass at one level of the busy level, 14 points that
  took 0.047 mm², which is gone. No held program changes
  ([decision 0066](docs/decisions/0066-adaptive-clearing-without-hacks.md)).
- **An operation's Tool tab shows its tool's number**, `T3` say, beside the
  tool's name. No program changes.
- **The tool library can be kept in a folder you choose**, one several
  computers share, say: **Tool library** in Settings. A folder that already
  holds a library is used as it is, and a folder with none gets this
  computer's. A library two computers have open is not written over by the
  one that is behind: its edit stays unsaved, it says so, and *Read again*
  takes what the other wrote. It is read again by itself, when nothing is
  unsaved, as its window or a tool picker opens.
- **Facing is offered.** Face is in the 2D menu without *Show operations
  not yet reviewed* turned on, with adaptive clearing, the 3D spiral and
  the grain finish. No program changes.
- **Every number field works out arithmetic.** `11+15/16` typed into a
  field becomes 11.9375, as do `(3/8)/2` and a whole number and a fraction,
  `11 15/16`; before, anything but a plain number was thrown away and the
  field kept what it had. A field for a length also takes a unit after a
  number (`2in`, `50mm`) and shows the length in its own unit. No program
  changes.
- **A model can be a box made in the job.** *Add box*, in the Models
  group's right-click menu and the Add menu, adds a box with no file: its
  panel has its size along X, Y and Z, and the transform every model has.
  It is loaded, picked from and cut as a model read from a file is, so a
  board to flatten or cut to size needs no drawing made elsewhere. In the
  job file it is a model with `box = [x, y, z]`, millimetres, in place of
  `path`; a job that has none reads and posts exactly as before.
- **A model's right-click menu has *Show in folder***, which shows the
  model's file in the system's file manager: picked out in its folder on
  Windows and macOS, its folder opened on Linux. A file that is gone has the
  folder it was in opened. No program changes.

## 0.14.0 — 2026-11-30

- **Adaptive clearing steers by the width of its cut.** Each step is
  turned until the width of the cut it takes, square to the way it goes, is
  the optimal load, where before it was the arc of the tool's edge in
  material. For a cut beside the tool the two are the same; with material
  ahead, as where a pass turns into a corner or starts, the same arc is a
  wider cut, past the limit. Over the proof parts and the held jobs the
  places where a pass took more than twice the load go from 87 to 5 (the
  full sheet, read too coarsely to tell, aside); the held slotted job's 48
  go to none. Worse: a fin's roughing newly leaves a crumb 0.08 mm wide, a
  free ring 0.1 mm² it could reach, and passes beside material thinner than
  the load go round on the spot more often; most parts are a little less
  efficient, the held slotted job's roughing 6 % longer on the owner's
  machine model, a user's bowl the same within 0.1 %. Every adaptive
  program changes: of the held jobs, the roughing of the dish, the grain
  dish, the 3D operations and the slotted job, their hashes recorded anew;
  the held rail jig, sheet and passes jobs post the same programs
  ([decision 0073](docs/decisions/0073-steer-by-the-width-of-cut.md)).
- **A grain finish.** A new finishing operation
  (`strategy = "grain-finish"`, a working name) cuts a bowl as its inside
  is commonly cut with a bowl bit: the ground gentler than its split, 22.5°
  to start, by lines along the stock's grain, back and forth, then each ring
  of steeper ground by a 3D spiral of its own, starting along the split over
  the lines' ends. On made-up dishes and a tray the floor and slopes go from
  12% to 25% along the grain to 65% to 85%, and on a user's bowl from 37% to
  45%, the walls as before, at between 10% less and 18% more time on the
  machine. It takes its grain from the stock's material and refuses, cutting
  nothing, where the stock gives none (CC113) and where its steeper ground is
  no ring round gentler ground (CC114), saying where and what to try. It is held whole on the
  made-up dish (`fixtures/jobs/grain.camcraft`); no other program changes. The
  app offers it among the 3D finishes, after the 3D spiral, its split beside
  its turns' way round
  ([decision 0067](docs/decisions/0067-grain-finish.md)).
- **3D Spiral ends its ground evenly where its area's edge runs across the
  foot of a wall.** Where the edge ran on a level floor just beside a steep
  wall, the surface ended in spikes up to a lattice edge long, and the
  spiral's turn along the edge followed each out and back: on the held grain
  dish's inside ring it turned sharply at 108 places, by 169° at the most,
  and went back round its middle at 3; now at none, with no gouge. The held
  grain job's finish changes, 5,320 mm fed where it was 5,329, 192.4 s on
  the machine by the run-time model where it was 194.6; no other held
  program changes, the 3D spiral's held dish among them
  ([decision 0051](docs/decisions/0051-one-spiral-that-follows-the-edges.md)).
- **Adaptive clearing's ways in take no more than a pass.** A helix's turn,
  a slot's lap and a ramp's lap now go down no more than the load by the
  level's depth over the width the entry cuts across (the tool's diameter
  for a slot or a ramp; for a helix, the ring its turn cuts over the turn's
  length), and no steeper than before. At a light load that is many shallow
  turns: the light pocket's helix goes down 0.125 mm a turn where it went
  0.59, and its bites over the limit go from 15 to 4; the held slotted job's
  slots 1 mm a lap where 2. Slower where the ways in took more than a pass
  (the held slotted job's roughing 25% longer on the owner's machine model),
  the same where they did not (a user's bowl within a tenth of a percent)
  ([decision 0072](docs/decisions/0072-an-entry-takes-no-more-than-a-pass.md)).
- **The checks run while working take a third of the time.**
  `scripts/check.sh` and `--since main` now leave to the full run (`--all`,
  `scripts/check.ps1`) the 49 tests that take ten seconds or more on their
  own, most of them whole jobs, and the seven golden ones: for
  a change to camcraft-core they took 1,205 s and 1,221 s on the owner's PC,
  and now 375 s and 477 s. The full run runs every test it ran before, the
  same 1,714, and every ignored test but the measurements named in
  `scripts/by-hand.txt`; its determinism gate reads what the test gate ran
  rather than building every crate a second time to run those tests again.
  The full run also runs the examples in the API documentation, which no
  gate had run. A failing test no longer keeps the other crates' tests from
  running, and each gate's time is in the summary. No program changes
  ([decision 0068](docs/decisions/0068-an-everyday-run-and-a-full-run.md)).
- **3D Spiral cuts a round dish exactly centred.** It refused one as a
  floor of two peaks, the two named a sixth of a millimetre apart beside
  its centre: where the lattice does not fall on the centre, the surface's
  vertices there make two highest points of the floor's one smooth peak, a
  thousandth apart in a field of 128. Over 40 squares and 40 discs round
  each of two such dishes, floor radii 5 and 8, 144 of the 160 areas were
  refused this way. Now what is inside the floor's last turn, which is one
  closed loop, is its one peak, and the spiral goes round it: 158 of the
  160 areas cut as one spiral, its centre within 0.12 mm of the dish's,
  and the two left, discs whose edge falls just where the tool leaves the
  part, are refused for peaks round their edge. A second peak or a saddle
  outside the last turn is refused as before, and a job that ran before
  posts the same program
  ([decision 0051](docs/decisions/0051-one-spiral-that-follows-the-edges.md),
  amended).
- **Adaptive clearing is scored by what it is for.** Where a run reads what
  its tools meet (`--chips`, and the app always), each adaptive operation
  gets two lines of the run's report: whether no move cut more than the
  limit (its largest cut's cross-section against the load's and the limit's,
  entries and slots included, and the most arc at a level), whether it left
  nothing it could reach and how even the stock it left on the part is,
  measured square to the part's surface rather than as a height, and
  whether any guard changed the path; then its efficiency (what it removed,
  over its load by its stepdown by its feed, over its time), at the feeds
  asked and on the machine where the setup has one, where its time goes by
  how hard the bit works and by kind of cut, and its chip against the chip
  asked of a tooth. The figures describe and decide nothing; no program
  changes ([decision 0069](docs/decisions/0069-what-adaptive-clearing-is-for.md)).
- **A finish leaves a wall sideways, not up along it.** A finishing pass
  was left, and entered, along an arc in its upright plane, turning to
  straight up: right off a floor, but off a wall the tool rose the wall's
  height with its side on the finished surface, likely to mark it. The arc
  now turns to the part's normal where the pass ends or starts, away from
  it: straight up off a floor as before, sideways off a wall, between on a
  slope, so the tool goes up with the lead radius of room beside it. On a
  user's bowl, finished by the 3D spiral, the ball now rises from the foot
  of its outside wall with 0.97 mm beside it where it had 0.02. Where that
  arc would reach the part or end in the material, the upright one is taken
  as before; the run's line says how many leads went off the part and how
  many went upright for want of room. Every finish over the part, Contour
  and Ramp take it; a trace's and the 2D operations' leads are as they were.
  A finish's link across and down to the next pass now goes across at the
  higher of its two ends, no lower than where the cut ended, so a lead that
  ends low or a lead-in that starts high does not make it lift: no program
  lifts more than before, and one held job lifts 69 times where it lifted 75.
  Their programs move; no check's result changes and none gouges
  ([decision 0065](docs/decisions/0065-leads-off-the-part.md)).
- **Adaptive clearing gets in more simply.** Where the helix asked for has no
  room, it is the largest that fits rather than half and half again. A slot
  down an area's middle starts its ramp at the end of its line nearest the
  tool wherever the tool's place is known: the held slotted job crosses
  56 mm to its slots where it crossed 115, a user's bowl 710 where it
  crossed 902. Whether an area is fit for a slot is decided exactly, by
  whether clearing has made a hole in it, rather than by shares of the
  tool. Programs move: the roughing of the held 3D test part and slotted job
  ([decision 0066](docs/decisions/0066-adaptive-clearing-without-hacks.md),
  amending [0036](docs/decisions/0036-adaptive-levels-order-and-entries.md)).
- **Adaptive clearing's links stay down wherever a way round is clear, and
  keep off the material.** A way round what stands between gave up after 400
  legs or among 64 corners and lifted: on a cone with a fine stepdown 23 of
  its 24 lifts were so, and 22 on a level of 42 islands. Now every corner
  within the length allowed is tried, and the search ends because they are
  few, not because a count runs out; a curve's corners are as many as keep
  the way round it within the precision the region is drawn to. A link
  could come to nine tenths of the tool's radius of the material anywhere;
  now it keeps the tool off it, but as near as its own end is where a pass
  starts in thin material. Lifts: the cone 24 to 1, the islands 24 to 1, a
  rounded pocket 17 to 3; a link that came 0.27 mm into the tool's reach is
  refused, and a few more lift for it. Programs move: the roughing programs of the
  held dish, 3D test part and slotted jobs, recorded anew on Windows and Linux
  ([decision 0066](docs/decisions/0066-adaptive-clearing-without-hacks.md),
  amending [0007](docs/decisions/0007-adaptive-clearing.md)).
- **Adaptive clearing's fine levels no longer fall a hair below the level
  above.** They came up from each level a fine stepdown apart, and the last
  fell wherever it fell, as close as a hair below the level above: a level
  of passes over the terrace for nothing worth one, 0.133 mm below it on a
  user's bowl. They are now spaced evenly up to the level above, as they
  already were up to a flat face. Programs with a fine stepdown move where
  it does not divide a slab whole; none of the held ones has one
  ([decision 0066](docs/decisions/0066-adaptive-clearing-without-hacks.md),
  amending [0036](docs/decisions/0036-adaptive-levels-order-and-entries.md)).
- **Adaptive clearing tells what it left, and where.** What the tool could
  reach and left, worth a pass by the job's tolerance, is now a note, CC248,
  with each level's leftover: how much, how wide at its widest, a point in
  it, and why it was left (narrower than the tool with no way along it, no
  room to go down into it, cavities not machined, or a bound reached). It
  was a run warning, and only above 1 mm². A guard, cap or fallback that
  changed the path, a pass ended going round on the spot or a way round given
  up at a cap, is a note too, CC247, with how often and where it was first
  hit. Neither fails a job. Where adaptive clearing would need more levels or
  tiles than it is bounded to, it now refuses, saying so, where it stopped
  short. No program changes
  ([decision 0066](docs/decisions/0066-adaptive-clearing-without-hacks.md)).
- **Adaptive clearing says which of its guards bit.** Every place in it
  that changes the path when it is hit, a guard against going round on the
  spot, a cap on a search, a threshold that refuses or shortens a step, or
  a fallback taken where the first way failed, is now counted as it is hit,
  and the run's log has a line for each adaptive operation naming those
  that were, with what it could reach and left, now as a volume too, and
  the most a step of its steering took on against the load's angle and the
  limit. Made-up parts, each built to provoke one of them, and a
  measurement that runs them and the held jobs and prints a table, are the
  baseline the rework of adaptive clearing is judged by. No program changes
  ([decision 0066](docs/decisions/0066-adaptive-clearing-without-hacks.md)).
- **A slot's laps no longer read its walls as the depth of their cut.**
  The chip reading counted a wall beside the tool toward a cut's depth
  where a later pass took it, so the laps of a slot down an area's middle,
  which run between walls the passes widening it take next, read the
  slot's whole depth, and CC239 noted them as full-width cuts that deep: on
  a user's bowl, 86 moves read 5.7 mm deep while each took at most 2.1 mm.
  A wall beside the tool is now never the depth of its cut, and a
  full-width cut is as deep as what it takes stands across its whole width,
  so a lap reads its own layer; a slot truly cut full width and deep is
  still noted. CC239 no longer notes anything on the held slotted job (3
  before), the held dish (8, its helixes), or that bowl (86). The depth
  classes, the Info panel's cut row and the colour by depth no longer read
  the walls beside the tool either. No program changes
  ([decision 0054](docs/decisions/0054-the-chip-a-tooth-takes.md)).
- **A slot along a line goes down no more than its stepdown in a lap there
  and back.** A slot down an area's middle that does not close is ramped
  there and back along the line, and its slope was held to the stepdown over
  one way along; but the tool passes a place again only after going to the
  end and back, so as it came to each end it met twice the stepdown across
  its whole width, at the cutting feed since slots are fed by their slope.
  A lap is now there and back, and the deepest layer anywhere along the slot
  is no more than the stepdown. On a user's bowl its open slots, which met up
  to 1.44 times the stepdown, meet at most 0.99 of it, for half a percent
  more time; no held program moves
  ([decision 0063](docs/decisions/0063-a-slots-ramp-fed-by-its-slope.md),
  amended).
- **A model or stock in use can be removed.** *Remove* on a model a setup
  machined or a stock was built round did nothing that could be seen: it
  was refused, and the refusal went to the log, which is closed unless
  opened. Now it removes it, taking it out of every setup and stock that
  names it, with every pick on it, as one edit that one undo puts back
  whole, and the log says what it was taken out of. The Edit menu names
  such an edit for the model or stock, where it said *several edits*; a
  model renamed or copied is named so too. A stock in use is
  removed the same way. Taking a model out of a setup with the x on its
  Parts tab now takes the picks on it in that setup with it too: they were
  left behind, and the setup would not run until they were picked again.
  No program changes.

- **The kinds of machine a motion starts from can be told apart.** A
  machine that does not say how it moves now shows each kind laid out to
  compare, lightest built first: its name, by how the machine is built and
  driven, machines of the kind as examples, its top speed and acceleration
  across and in Z in the units showing, and where its figures come from. A
  fourth kind is new, a fast gantry router with ball screws, such as the
  Onefinity Elite, with figures fitted from timed runs of one; the others are
  a light router driven by belts (such as the X-Carve), a router driven by
  lead screws (the LongMill) and a heavy cast-iron router with ball screws
  (the Tormach 24R, once called the desktop router). Once chosen, the card
  says which kind the figures started from, and that a machine's own come
  from its controller's axis settings
  ([decision 0053](docs/decisions/0053-how-a-machine-moves.md), amended).
  Nothing gets figures unless a kind is chosen; job files are as they were.
- **A tool changer's spindle body is checked above each tool's holder, and
  one is built in.** On a machine whose tools sit in holders of their own,
  its nose is the spindle's body above the holder's gauge line, and is
  checked, avoided and drawn standing on each tool's holder; before, only the
  holder was. A new System machine, a 4 HP ISO30 ATC spindle, has its body
  from the 3D model its seller publishes of the AV40S. The Nose tab's
  **Start from…** lists collet spindles, then tool changers, each saying on
  hover what it is. No built-in machine had a body above a holder, so no job
  that names one checks or cuts differently; one written by hand with a
  tool changer and a nose is now checked with it
  ([decision 0021](docs/decisions/0021-shank-and-holder.md), amended).

- **A new adaptive operation cuts deep and narrow, with a preset too.** A
  preset's stepdown, how deep its bit may cut full width,
  became a new adaptive operation's stepdown: with the System library's
  1/4" bit in hardwood, 1.6 mm levels at 40% of the bit. Adaptive now keeps
  its stepdown as deep as the flutes allow, its load the width at which that
  depth takes the preset's full-width cut's cross-section (11% of the bit in
  hardwood, 22% in softwood), its fine stepdown on at the preset's depth so
  the finish is left no more than today's roughing leaves it, and the
  preset's depth the most its slots and helixes go down a lap. At the
  preset's feed it takes two and a half times the material a minute it did;
  on a user's bowl the roughing's time at its feeds is 62% of what it was,
  leaving the finish the same. Without a preset, a hardwood full-width cut
  a quarter of the bit deep is taken, which is gentler, and slower, than the
  0.4 of the bit at full depth a new operation had. A saved job reads as it
  did ([decision 0064](docs/decisions/0064-how-deep-and-how-wide-adaptive-cuts.md)).
- **Adaptive clearing feeds a slot down an area's middle by its slope.** A
  slot went down a little each lap round its area, a shallow ramp, and all of
  it, with its lap at the level, was fed at the ramp feed: on a user's bowl,
  whose ramp feed is its plunge feed, two thirds of the roughing's time. It
  is now fed at the cutting feed, but never going down faster than the
  plunge feed; and it comes down through the air above the material at the
  ramp angle, the most a lap goes down kept for the material, so the safe
  distance no longer costs a lap at the shallow slope. On the bowl the
  roughing's time at its feeds is about half what it was, taking off the
  same material; the held slotted job's is 29% shorter. Helixes and other
  ramps are as they were
  ([decision 0063](docs/decisions/0063-a-slots-ramp-fed-by-its-slope.md)).
- **A lift that could have stayed down is measured to where the tool comes
  back to the material.** A lift onto a ramp or plunge that cuts, as a slot
  cut by ramping along its middle is, took the ramp's cutting into its
  time, minutes of it, and was asked whether going straight across would
  have cut anything all the way to the ramp's far end. A lift now ends
  where the tool meets the material again: the start of the next move that
  is not a plunge or a ramp, or partway down the first plunge or ramp that
  meets material. Its time is what staying down could have saved at most,
  with no cutting in it, and it is asked straight across to there, at the
  higher of where it left and where it comes back to the material. On the
  example with a machine, the roughing's lifts that could have stayed down
  go from 82 of 320, taking 10:38, to 107 of 320, taking 8:24 (CC243). The
  Analyze tab no longer counts lifts not asked: every lift is asked.
- **An entry is noted as fed down from too high only by more than the
  program can state.** An entry read a micron and a quarter over the safe
  distance was noted, with *the highest 2.00 mm*. CC242 now notes an entry
  only past the safe distance by more than the reading can tell, a micron,
  and than the program can state, a step of its last place, and prints the
  height to as many places as tell it from the limit
  ([decision 0058](docs/decisions/0058-does-the-path-make-sense.md)). No
  program changes.

- **Adaptive clearing takes a strip beside a slot in a pass, not dozens.** In
  a closed channel barely wider than the bit, slotted round its middle, the
  strip left on each side was taken a couple of millimetres a pass, each pass
  linked to the next: with its step grown long running straight, a pass that
  turned onto the edge of the room the bit has found every heading it tried
  leaving that room, and ended. A step that finds no way on is now halved
  and tried again before the pass ends, and a pass along such a strip
  follows the room's edge whole rather than in pieces. On a made-up channel
  the strips are taken in 2 passes where they took 49; in the held slotted
  job the roughing has 44 passes where it had 58, 22 rapids where it had
  28, and is 3% shorter fed, taking off the same material. No other job's
  program moves
  ([decision 0062](docs/decisions/0062-a-step-longer-than-the-room.md)).
- **Playback and Analyze are greyed out until there is something to play.**
  A setup not yet generated no longer says it plays back once it is; its
  Playback and Analyze tabs are faded and take no click. One generated before
  the setup changed still says it is out of date.

- **Two cuts side by side.** *Keep to compare* on the Analyze tab holds its
  reading; change the job and make it again, and the tab shows kept against
  now: every figure in three columns with the difference, now less kept,
  and each graph drawing both, the kept as a dotted violet line. The kept
  reading outlives runs and edits, is never saved, and goes with *drop* or
  when the job closes. Two operations read can be set side by side, the
  first against the second, the same way. A difference is a number with its
  sign; nothing is coloured better or worse. Two operations side by side
  each run over their own whole length. Figures that apply to nothing read,
  a finish's depth on a roughing, which side where no direction was asked,
  are left out
  ([decision 0059](docs/decisions/0059-two-cuts-side-by-side.md)). Going to
  a move, from the tab, the checks window, a mark or a steep descent, now
  frames it with what is round it.

- **Does the path make sense.** From what each tool meets as it cuts, every
  operation is measured for what a person checking it would ask about, a
  section of its own on the Analyze tab: what each helix or ramp entry took
  against the tool's own body sunk as deep; how long and how far each kind of
  move is fed through air; how far entries are fed down before they meet
  material; lifts, and those that could have stayed down; the time with the
  material on the tool's right, climb, or its left, conventional; turning
  back in material, a figure only, as an offset pocket turns back at every
  ring by design; a finish cutting deeper than its bit; and the share of
  the time at the entry feeds. Past a limit the job sets or the measure's own
  definition gives, the checks note it, CC241 to CC246, each with its worst
  move to go to; a note never fails a job, and no program changes. The
  command line notes them with `--chips`
  ([decision 0058](docs/decisions/0058-does-the-path-make-sense.md)).

- **Analyze: what a cut does, over all of it.** A third tab beside Setup and
  Playback plays the setup back as Playback does and fills the panel on the
  right with what the operations read do: the operation selected in the
  tree, others picked with a button each, or the whole setup. Figures first:
  the time on the machine and at the feeds asked, how far it feeds, how long
  in material and in air, how the time cutting splits between a chip thin,
  in the window and thick, the largest chip, the deepest cut and how far it
  cuts full width, its entries down a helix, a ramp or straight down, its
  lifts, and the material removed. A line says what is read and whether the
  tree or the tab's buttons chose it. Then graphs on one time axis, the
  playhead through them all: the chip with its window, the speed reached
  against the feed asked, the depth and width of cut, the removal a minute
  and the height, each pixel's least to most drawn faint and its mean as a
  line; click or drag to move the playhead, hover to read them. The removal
  a minute, here and on playback's Info tab, is taken over a quarter of a
  second of cutting at least: a move of a moment carries a whole simulated
  cell, and alone read hundreds of cm³/min. The Info tab says a cut's width as
  *49% of the bit wide*.
  Then the time cutting by chip thickness, and what the checks found, each
  with *show me*. Nothing of it fails a job, and no program changes
  ([decision 0057](docs/decisions/0057-the-analyze-tab.md)).

- **Your machines have a library of their own, as your tools do.**
  **View → Machine library** lists your machines and, under them, the
  built-in ones as System machines, which can't be changed and are copied
  out of. A machine is edited in place: its description and spindle, whether
  its tools sit in holders of their own, its nose as segments with a drawing
  of it holding a bit for scale, and how it moves. A nose can start from a
  System machine's and a motion from a kind of machine, so nothing needs
  measuring first. The library saves itself as you edit, beside the tool
  library (`machines.toml`), with undo and redo. A setup's *Machine* row on
  its Post tab now offers the job's own machines, yours and the System ones,
  and copies the one chosen into the job, never linking it, as a tool is
  copied: change a machine in the library and a job takes the change when it
  is chosen again. Job files are as they were, and no program changes
  ([decision 0055](docs/decisions/0055-a-library-of-machines.md)).
- **Playback says what the tool does under the playhead.** Every run in the
  app now reads what each tool meets as it cuts, and playing back, the panel
  on the right has two tabs: *Properties*, the panel for what is selected in
  the tree as it always was, and *Info*, shown first, which says of the move
  under way: its operation and tool; its kind, and which move it is of how
  many; the
  fastest the machine gets to of the feed asked, where the setup's machine
  says how it moves; its chip against the window its bit wants, with a small
  gauge of thin, in the window and thick; how deep and how wide a share of
  the bit it cuts; how much material the simulation takes on it a minute;
  what the stock is made of, whose window the chip is held to, and that it
  is taken to be hardwood where the stock does not say; the time; where the
  tool is; and what the checks found there. Nothing of
  it lies over the view, and its rows keep their places as it plays. The
  Analyze tab has the same at its top, under a header that folds. In air it
  says so; a tool that does not say its flutes, or an operation with no
  spindle speed, says why it has no chip. *Colour by*, in
  the Show panel, colours the toolpaths by the chip, the speed reached
  against the feed asked or the depth of cut, with a legend, as well as by
  the kind of move; moves in air are faint, and the classes to look at first
  are drawn wide. What the checks found at a move is marked on the path, and
  a click on a mark takes the playhead there. How deep a cut is now comes only
  from what the tool cuts: a wall it runs beside, or one a pass stops short of,
  no longer counts, so CC239 names far fewer full-width cuts, and none deeper
  than what each takes. A depth is past a line only by more than the reading
  can tell, a micron, so a 3 mm cut on a 6 mm bit is not a CC239 slot and is
  coloured *a quarter to half the bit*; a chip is out of the window only by
  more than it is known to, and the Info tab prints it to as many places as tell
  it from the window's end. Nothing of it fails a job, and no program changes;
  generating takes a quarter to three quarters longer
  ([decision 0056](docs/decisions/0056-what-the-tool-did-in-the-app.md)).
- **A stock can say what it is made of, and which way its grain runs.** Its
  panel has a Material card: the kind (softwood, hardwood, plywood, MDF,
  hard or soft plastic), the wood from a short list of species or its
  density typed in, and the grain along X, along Y or at an angle, drawn
  faintly on the stock's underside in the view, under the part and the
  paths. In the job file it is the stock's
  `material`. The chips, on playback's Info tab, *Colour by chip*, the
  Analyze tab, the run's report and CC238, are held to a bit maker's chart
  for that kind of material, and say which; a stock that does not say is
  held to hardwood's, as before, and now says it is assumed. Soft plastics
  have no chart, and their chips are not measured. Where the grain is given,
  a new note says how much of an operation cuts a wall conventional against
  the grain, where tear-out is likely, and where the longest such stretch is
  (CC240), marked on the path and on the Analyze tab like the other notes;
  climbing it presses the fibres in instead. It is a flag, not a prediction.
  A material changed reads the setup again keeping every toolpath: nothing
  is worked out again and no program changes, and a job that says nothing of
  its stock's material runs as before
  ([decision 0061](docs/decisions/0061-what-the-stock-is-made-of.md)).
- **Adaptive clearing no longer goes down a helix, again and again, into
  material that is hardly there.** On a user's bowl it went down ten helixes
  in a row at one level, each into a strip under 5% of the tool's width,
  each bore holding under 2% of what a full one would. A flat face had two
  levels less than a micrometre apart, one at the height the model says and
  one at the face's top found from its triangles; the lower could not go
  over the face and left the higher only a strip of stock over it. A flat
  and a peak within a tenth of the tolerance are now one level, the higher,
  as flats among themselves already were. And nothing narrower than the
  tool is gone down into any more: it is taken along from the side, staying
  down where the way is clear, or left where it is too thin to be worth a
  pass. On the bowl the roughing has no helixes where it had 10, 38% fewer
  passes and 36% fewer rapids, and takes off the same material. Adaptive
  programs that had such levels or strips change; of the jobs held to
  recorded programs, the 3D test part's roughing does
  ([decision 0060](docs/decisions/0060-going-down-only-where-it-is-worth-it.md)).
- **The Settings window is laid out so it reads at a glance.** Its second
  unit, inches, was drawn over the Generate setting, and the Themes folder
  button over the setting below it; now each setting's controls sit on one
  line, the four settings stand well apart, the note that jobs and programs
  stay in millimetres is under Units, and the window has room inside its
  edge. The settings, and what they do, are the same.

## 0.13.1 — 2026-11-25

- **A run can say what chip each tooth takes, and where it is thinner or
  thicker than the bit wants.** Asked (`camcraft job --chips`), as each
  operation is cut into the simulated material, what of the tool is in
  material on every move is read, and the
  chip each tooth takes there worked out at the speed the machine reaches,
  where the job says how it moves, or at the feeds asked where it does not.
  After each operation's line the run's report says what share of its time
  and length in material cuts a chip below, inside and above the window a
  maker's chart gives for its bit's diameter, and its largest chip and where.
  A new note says where more than a quarter of the time in material of an
  operation that clears material, roughing or facing, cuts a chip under the
  window, where an edge is likely to rub rather than cut (CC238); a finish
  takes a thin chip by design and is not noted. Another says where a
  full-width cut goes deeper than half the bit's diameter, where chips have
  no way out but up (CC239).
  Nothing to enter: the tool's diameter and flutes and the spindle speed are
  the job's; a tool that does not say how many flutes it has gets no chips,
  and the report says so. These are flags, not predictions, and no program
  changes. It is read only when asked, since it makes a run a fifth to a half
  longer on 3D finishing
  ([decision 0054](docs/decisions/0054-the-chip-a-tooth-takes.md)).
- **A job with slot clearing on and a negative `slot_width` is no longer
  refused.** The setting is read and kept as written and does nothing since
  the slot became the tool's width
  ([decision 0052](docs/decisions/0052-open-an-area-along-its-middle.md)), so
  no value of it is a reason to refuse a job.
- **`bash scripts/check.sh` checks the crates a change can affect on Windows
  too.** Run with no options or with `--since`, it stopped where `python3` is
  Windows's stand-in that only says Python is not installed, and where it did
  find a Python it would have counted every change as one to every crate. It
  now uses whichever of `python3` and `python` runs.

## 0.13.0 — 2026-11-25

- **Adaptive clearing's slot clearing now opens each closed area along its
  middle.** Ticked, a closed area is gone into along a slot the tool's width
  down its middle line, round it where the area is a channel round a part,
  ramped a little deeper each lap, and then cleared out from it, in place of
  the helix; before, it cut a straight slot after the helix, which in a
  curved channel was a short chord. A job that has it on cuts differently
  now. On a user's bowl, the channel round it went from loops across it,
  three quarters of the predicted time, to long passes along its walls: the
  roughing is 60 % shorter by a simulator fitted to that machine
  ([decision 0052](docs/decisions/0052-open-an-area-along-its-middle.md)).
  It is off to start, a switch to try. **In the slot the tool cuts its full
  width, a heavier cut than the rest of the operation:** each lap goes down
  no more than *Most per lap* (`linking.ramp_stepdown`), or a third of the
  tool's diameter where none is given. Try it on scrap first. *Slot width*
  is no longer shown: the slot is the tool's width, and a job that sets
  `slot_width` still opens and keeps it as written. The run's summary says
  how many slots were cut.
- **A machine can say how it moves, and a run then says how long each
  operation really takes on it.** A job's machine may give each axis's top
  speed and acceleration and its junction deviation
  (`[machines.NAME.motion]`), best fitted from a timed run. Each operation's
  line in the run's report then gives its time on the machine, speeding up
  and slowing down as it does and slowing for corners and arcs, beside its
  time at the feeds asked, and a line gives the setup's. A new note says
  where an operation's cuts go well under the feed they ask for, and what
  share of them goes at under half of it (CC236); another, where a feed is
  faster than the machine goes, which is timed at its top speed and posted
  as written (CC237). The app's machining times are the machine's then too,
  and its *Motion* group, under *Machine* on a setup's *Post* tab, edits
  them, shared by every setup on that machine, starting from a kind of
  machine you pick (a light belt-driven hobby router, one with lead screws,
  a desktop router with ball screws) whose published figures you then
  replace with your machine's own. The time is from where each operation's
  path starts: not the tool change, nor the first approach from wherever the
  machine is, so a controller's clock reads a second or two longer. A machine
  that does not say is reported as before, and no program changes.
- **A 3D spiral follows its boundary exactly where the boundary crosses the
  part.** Its last turns followed the steps of the grid the surface is
  sampled on, a third of a stepover in and out all round, and turned sharply
  at each; on a user's bowl bounded by its outline, with the tool's centre on
  it, 961 sharp turns were said (CC227). Now the surface ends on the
  boundary's own line, and the turns beside it follow it smoothly.
- **Whether a 3D spiral is refused no longer turns on rounding.** Places on
  the surface the tool rides less than a hundredth of the tolerance from a
  point of the grid it is sampled on, or from where the surface ends, were
  kept apart from it, and the spiral's blend over them could put a false
  peak there on one computer and not on another, or with the part turned a
  thousandth of a degree. They are that point now. Programs from the 3D
  spiral and Scallop move by under a hundredth of a millimetre where the
  surface had such places.
- **A 3D spiral is said to go back round its middle only where the path it
  cuts does.** The warning (CC231) read the line drawn across the surface
  before it is smoothed, and could be given where that line stepped back by
  a millionth of a millimetre crossing a sliver of the surface, which no
  program shows. It now reads the path as laid on the part, and each stretch
  of it that goes back is one place.
- **A 3D spiral going back round its middle has a check code of its own,
  and both it and the pieces off the spiral say where.** CC229 was given to
  two findings; the spiral going back round its middle is now CC231, and
  each names the first place in the job's coordinates (X, Y and Z) and is
  at the move nearest it, as the sharp-turn warning is. A spiral's warnings
  read the same in the run's warnings and in the checks.
- **Drilling no longer shows *Largest drop while cutting*,** which did
  nothing there: a drill's feed down is its own. A drilling job that sets
  `max_cut_step` still opens and keeps it as written.
- **Scallop and the 3D spiral say when a search stopped at its bound.**
  New notes say how many places where the ground ends were found only to
  the bound of their search (CC233), and, for the 3D spiral, steps between
  its turns found only to theirs, so closer than they need be (CC234), and
  bands whose flips to Delaunay stopped at theirs (CC235). A new warning
  says when prisms of the surface the tool rides were left out, a hole in
  it the passes over it may cut wrongly (CC232); none has been seen.
- **A fault in camcraft's own work stops the operation and says so,** where
  it was guessed past before: a level move into the part with nothing found
  holding the tool there, or a lattice short of what it needs, was taken as
  machined ground. None has been seen on any job.

## 0.12.0 — 2026-11-24

- **Only the operations reviewed so far are offered: adaptive clearing and
  the 3D spiral.** The operations are being gone over closely one at a time.
  Until one has been, the menus that add an operation list it only with
  *Show operations not yet reviewed* ticked in Settings, in its usual place
  and marked *(not yet reviewed)*. A job that already has one opens, edits,
  runs and posts as before, its panel noting quietly that it has not been
  reviewed yet, and `camcraft post --strategy` takes every strategy, its help
  listing the reviewed one first and marking the rest.
- **The 3D spiral's Direction is clockwise or counter-clockwise,** its way
  round seen from above, where it read climb or conventional, which seemed
  not to apply when one spiral cuts a wall round a hollow one way and a wall
  round a boss the other. Each choice says on hover which walls it climbs
  with the tool's spindle; the job file keeps climb or conventional as
  before.
- **The 3D spiral no longer offers slowing down in corners.** Corner feeds
  take one side of the passes as the material's for the whole operation, and
  the spiral has it on one side round a hollow and on the other round a boss:
  round a boss they left the corners that load the tool at full feed. A job
  that asks for it on a 3D spiral is read as before and cuts at its feed.
- **Clearer names on the Geometry and Passes tabs.** The boundary's *Tool*
  is *Tool position*, its choices *centre on boundary*, *inside boundary* and
  *outside boundary* (it read *reaching in from outside*); *Deepest step cut*
  is *Largest drop while cutting*, its help saying what it does: a pass that
  would drop almost straight down further than that ends there, and the
  tool lifts and comes back in below. The job file's keys and values are as
  they were.
- **With smoothing on, the 3D spiral's arcs join tangentially.** Its short
  moves are fitted with arcs and lines that leave each join in the direction
  they arrived in, seen from above, where the fit the other strategies use
  only keeps within the tolerance and leaves a small turn at each join, which
  a controller with no corner rounding slows for. Smoothing is off unless the
  job asks, as before.
- **A new finish, the 3D spiral: one continuous spiral over a bowl, with no
  links** ([decision 0051](docs/decisions/0051-one-spiral-that-follows-the-edges.md)).
  Its turns follow the part's edges where they are near them, the edge of
  the area at the Bottom and both edges of a flat rim, and change shape
  gradually between, so the middle of a floor is cut in smooth ovals, with
  no point or line down it, and the rim is crossed without a break. The
  stepover is a maximum: no two neighbouring turns are farther apart, and
  where edges come closer the turns close up, so the path is longer than at
  a constant stepover. It goes from the middle out unless asked to go from
  the outside in, and round one way, climbing on a wall round a hollow
  unless asked. It is in the job file (`strategy = "3d-spiral"`), the app
  (*3D spiral*, after Scallop) and `camcraft post --strategy 3d-spiral`. A
  floor with two deep places is refused, saying where, and faces to machine
  or avoid are not offered. Where it crosses a sharp edge that is not a rim
  flat, as a pocket's corner, it turns with it, and the checks say where
  (CC227). On a user's bowl it is one pass where Scallop linked its rings,
  13% longer, and by one model of a controller's planning it runs in 5.5
  minutes where Scallop's program takes 6.1, slowing below half feed in 49
  places where 388; it takes 56 s to work out where Scallop takes 35.
  `fixtures/jobs/dish.camcraft` roughs a made-up dish and finishes it with
  one, its programs held byte for byte.

- **Scallop's rings run smoothly down steep ground and on down beside the
  part** ([decision 0050](docs/decisions/0050-the-tool-surface-from-exact-crossings.md)).
  Scallop measured its rings over a heightmap of drops from above, which
  puts a wall a whole cell wide and, where the tool leaves a bulging part,
  turns a hair of facet into tenths of a millimetre of height. Its ground is
  now the surface of places the tool's tip can be, walls and the flank
  beside the part faces of it, built from exact drops and exact level moves
  and cut at the Bottom. The rings down the flank are the field's own, so
  there are no level rings below where the tool leaves the part; outside in,
  those wholly down the flank are cut first, from the top down, to the level
  cut at the Bottom, which the surface knows from how it was built rather
  than from a drop that comes out either way there. Each ring point is
  dropped where the ground is gentle and found by a level move at its own
  height where it is steep. On a user's bowl the rings round its outside
  rise and fall by more than 0.02 mm 16 to 34 times where they did about
  2,000, with no lifts and 4 to 5% less fed; on `ops_3d` no pass is broken
  at a wall where 9, and 4 each way, were, and its Scallop feeds 6 to 9%
  less and outside in no longer has the shank meet the stock. Building the surface makes a run 11 to
  39% longer on the bowl. Outside in, where the ring at the Bottom and the
  first over the part's edge are a step apart in height, the tool can still
  lift between them. The Parallel, Contour, Spiral and Radial
  programs after a Scallop move where an approach or retract over the stock
  the Scallop left moved.

- **A link beside the part can rise onto it without lifting**
  ([decision 0045](docs/decisions/0045-a-gouge-check-on-the-part-itself.md)).
  A link staying down from a pass beside a wall was refused wherever the part
  along it reached above its lower end, so it could never climb from beside
  a wall onto the part; it is now refused only where the tool along it would
  go into the part, asked exactly as the program's check asks it. The router
  jig's finish lifts twice less, and one link each in `ops_3d`'s Parallel and
  the passes job's Spiral, Radial and morphed Spiral is a straight feed where
  it was a lead-out and a hop.

- **Scallop finds its points round a wall exactly.** Where a ring crosses
  steep ground, its point at the field's height is found across the slope
  by a level move at that height to where it first goes into the part, in
  place of halving on drops to a hundredth of the tolerance. Points move by
  a thousandth of a millimetre at most but for a few dozen on `ops_3d`;
  lifts, passes broken and every check are as before, a little less stock
  is left, and `ops_3d`'s Scallop feeds 0.1% further inside out.

- **A straight move can ask where it first goes into the part**
  ([decision 0049](docs/decisions/0049-where-and-how-the-tool-touches.md)).
  The first touch counts the tool standing on a floor at its level as
  touching it, everywhere along the floor; the first entry leaves what it
  stands on out, and finds where a triangle's own drop first rises more than
  1e-10 mm above the tip: exactly, to rounding, as looking along the move a
  ten-thousandth of a millimetre apart finds it, and the tool there clear.
  The hair is past the rounding of a level face's drop, which a hair of
  nought is not. Nothing reads it yet. No program changed.

- **Fixed: CC112 could refuse a good move beside an upright face**
  ([decision 0045](docs/decisions/0045-a-gouge-check-on-the-part-itself.md)).
  Where the tool, shrunk by the slack, passed an upright face at exactly its
  radius, to rounding, the check could take the face as one the tool might
  touch with its tip, and refuse the move as in by as much as the face stood
  over the tip: a 6 mm ball resting on a face's top edge was called 2.40 mm
  in where it was the slack clear. 0.11.1 has this fault. The tool is now
  taken to touch such a face no lower than its rim, as nothing of it is
  further out. No program changed.

- **The first readers of where the tool touches were tried, and none kept**
  ([decision 0049](docs/decisions/0049-where-and-how-the-tool-touches.md)).
  The slope a slope range keeps a stretch by, where Contour and Ramp pull
  a ring onto the wall, and which sheet Pencil's tool rests on were each
  read from the new contact instead of the drops they make, measured, and
  taken back out. A slope from the normal broke Contour's rings where they
  run round a wall the drop does not see; a level first touch counts the
  tool resting on a floor at the level as touching it, which Contour's
  levels at every flat's height are; Pencil, in a little over half the
  time, found some of its lines up to 0.17 mm from where they were. No
  program changed.

- **A drilled hole is come down to at rapid onto its R plane**
  ([decision 0046](docs/decisions/0046-passes-that-know-what-they-are.md)).
  Every hole of a drilling after the first was come down to its R plane,
  2 mm over its rim, the last 2 mm at the plunge feed, through nothing but
  air. A pass can now say that it starts clear of the part, as a hole's
  does at its R plane, and onto such a start the tool rapids down as far as
  the material under it allows, feeding only what is left. So with canned
  cycles on, every hole is called from the same R as the first (`R22.` on
  the test part, where the rest were `R24.`). Where stock stands over a
  hole's rim, the rapid still stops the safe distance over the stock, as
  before. Of the example programs only the sheet's block holes changed: at
  each hole after the first, that 2 mm is now a rapid.

- **What a pass is told is read**
  ([decision 0046](docs/decisions/0046-passes-that-know-what-they-are.md),
  stage C). Where a stage worked out what a pass is from its moves and the
  pass now says it, the stage reads what it says, and works it out as
  before only where the pass says nothing. Feed optimisation slows only
  the corners that turn into the material on the side each pass says its
  material is on, rather than the side the operation's direction gives
  every pass. A helix down into a pass turns, and goes down off, that same
  side. Tabs go on the rings that say they are closed at the deepest level.
  Ordering by level groups passes by the level each says it is cut at,
  rather than by the height it starts at. No program changed: wherever the
  example jobs go, what the passes say is what was worked out. Three
  stages that tested whether a pass closes were found to ask whether its
  ends meet, which its moves answer exactly, and are left as they were.

- **A program names the build that posted it**
  ([decision 0047](docs/decisions/0047-a-saved-job-keeps-its-meaning.md)).
  The second line of every program, which said
  `(generated by camcraft -- verify before running)`, now says which camcraft
  posted it: `(camcraft 0.11.1+a1b2c3d)`, the version and the first seven
  digits of the commit it was built from, with `.dirty` after them where the
  build's files differed from that commit, or the version alone for a build
  made without its repository, as from a source archive. The Centroid
  profiles write it in capitals with a space for the `+`, which their
  comments do not hold: `(CAMCRAFT 0.11.1 A1B2C3D)`. A saved job's
  `written_by` and `camcraft --version` name the build the same way. A
  profile of your own can name it with `{build}` in its `header` or
  `footer`, as `{name}` names the program. Nothing else in any program
  changed.

- **The engine can ask where and how the tool touches the part**
  ([decision 0049](docs/decisions/0049-where-and-how-the-tool-touches.md)).
  A drop straight down said only how high the tool comes to rest. Now it also
  says the point of the part it touches, whether a face, an edge or a corner,
  the normal of the surface there, and where the tool is held twice, in a
  crease. A second question moves the tool straight, level or not, and says
  where it first touches the part: resting on it, or meeting it with its
  upright side, as against a wall. Both are exact, the second by the gouge
  check's own search. Nothing reads them yet, so no program changes; they are
  what slopes, walls, Pencil's sheets and the level bands will be worked out
  from, in place of differences of drops and searches round a point.

- **Flats are the level planes, and crowns are tops**
  ([decision 0044](docs/decisions/0044-exact-shapes-from-the-kernel.md),
  stage 3). The setup's part now knows which face of which copy each of its
  triangles is, and what each face exactly is. A flat is a face the file says
  is a plane lying level; a top is where the part stops rising, such as a
  dome's crown. Flat no longer cuts a ring at the top of a dome or a crown,
  and the rings at flats after a finish no longer go round one; adaptive and
  pocket clearing keep their level there, with flat areas on, so a crown is
  cleared by the rough and not left as a slab. On `ops_3d`, Flat in a job
  whose rough has flat areas off now leaves the rough's slab on the dome's
  crown (253 mm³ on the part where 192); with them on, as by default, the
  rough takes it. An STL model's flats are found from its triangles as
  before.

- **Each strategy says what its passes are**
  ([decision 0046](docs/decisions/0046-passes-that-know-what-they-are.md),
  stage A2). As it writes a pass, each strategy but Scallop now records what
  it knows of it: whether it closes, whether it runs over the part or round
  it at a level (and which), which side the material it cuts is on, and for
  a 2D cut and a drilling which area or hole it is. A fact a strategy cannot
  state for certain is left unsaid, and nothing yet reads any of it. Every
  program is byte for byte as before.

- **What a pass is survives everything done to it**
  (decision 0046, stage B). Ordering, the Top and Bottom trims, the faces
  avoided, the holder check, tabs, smoothing, corner feeds and linking now
  carry each pass's facts through to the path a program is posted from. A
  piece of a pass cut short is said to be open, a pass turned round to cut
  the other way has its side turned too, and a pass lifted clear of the
  holder no longer says it lies over the part or at a level: what is no
  longer true is dropped, never carried. Still nothing reads them, and every
  program is byte for byte as before.

- **The distance along the surface is true at obtuse corners**
  ([decision 0048](docs/decisions/0048-the-march-on-any-triangle.md)). The
  march that measures Scallop's field gave a triangle's obtuse corner the
  way along its nearer edge, so on a mesh of corners a little over a right
  angle the distance drifted toward distance along the edges. Each such
  corner is now split by a virtual edge to a corner found by unfolding the
  triangles beyond it, and a plane front is carried exactly across them.
  It is for a ground with real nodes down a wall: on today's grounds nearly
  every obtuse corner touches an edge bent down a cliff, which is not
  unfolded, and every program is byte for byte as before. Scallop's report
  counts what became of the corners.

## 0.11.1 — 2026-11-22

- **Fixed: a program could cut into the part without being refused**
  ([decision 0045](docs/decisions/0045-a-gouge-check-on-the-part-itself.md)).
  The only check of the cutting moves compared the simulated material, a grid
  0.07 mm across on a small block and 0.3 mm on a full sheet, with the part on
  the same grid, allowing a whole cell. Until now a program could cut away a
  rib or pin narrower than three cells of that grid, cut up to a cell into a
  part's outline or a through hole's wall at any depth, or cut a face less
  deep than a cell, and pass. A new check, CC112, refuses it: along every move
  the program feeds on, the cutter, shrunk by the tolerance, must keep out of
  the part itself, with no grid. It is answered exactly, triangle by
  triangle, with nothing sampled and nothing left undecided. It names
  the move, where, and how deep, and says when a drill is wider than its hole.
  Drills, V-bits and thread mills are held to it as exactly as end mills. A
  chamfer and a thread are cut into the part on purpose as the job declares
  them, from their picks and settings, no longer from what the strategy
  reported. CC226 warns where an operation cut into the stock it was asked to
  leave. The grid check, CC107, still runs, and the material is what it was.

- **Fixed: finishes and links over the part could go a few microns past the
  tolerance into it** ([decision 0045](docs/decisions/0045-a-gouge-check-on-the-part-itself.md)).
  CC112 found the rail-jig example's Parallel finish 0.0043 mm past its
  0.05 mm tolerance, and links over the part 0.0022 mm past 0.01: a span laid
  on the part was kept when its middle was near the chord, which says nothing
  of the rest of it. Now every span a finish, a link, a half turn or a helix
  lays over the part is kept only where the tool along it, shrunk by the
  tolerance, keeps out of the part, the question CC112 asks, by the same code,
  and split where it does not. A short span is shown clear from the tool
  resting at its ends alone, and the linker asks of the way it chose, so a
  finish takes about as long as before. The programs these lay change a
  little: of the example jobs held byte for byte, only the rail jig's finish,
  127 spans that went in now split.

- **A saved job keeps its meaning**
  ([decision 0047](docs/decisions/0047-a-saved-job-keeps-its-meaning.md)).
  A job file leaves out every setting at its default, as the app saves it and
  as a job is written by hand, so a default changed in a later camcraft would
  have changed what every saved job cut, saying nothing. Now what a file of a
  format means never changes: a setting it leaves out has the default of its
  format. Format 1's defaults are recorded, every setting of every strategy,
  and a test fails when the code's differ, until it is decided what files
  already written mean by the change. A file of an older format is read as
  this build's a step at a time, each step writing the old default where the
  file left it out, and the app and `camcraft job` say it was; the file is
  left as it is until it is saved. One newer than the build is refused,
  naming both formats. A saved job says which camcraft wrote it, on the line
  after its format (`written_by = "camcraft 0.11.0"`), for the person reading
  it; nothing reads it for meaning, and a file written by hand leaves it out.
  Format 1 is the first, so nothing reads differently, and nothing a job cuts
  changes.

- **Fixed: drill cycles drilled where the program was checked not to**
  ([decision 0046](docs/decisions/0046-passes-that-know-what-they-are.md)).
  With a post set to write canned cycles (`drill_cycles = true`), the cycles
  were written from the list of holes the drilling was asked for, not from
  the path the simulator cut and the checks passed. Two things were wrong.
  With a holder that could not reach a hole, the program drilled that hole
  anyway, though the path leaves it out. And under stock standing more than
  2 mm over a hole's rim, the cycle rapided down into the stock to its R
  plane, 2 mm over the rim, where the path stops rapiding a safe distance
  over the stock and feeds from there. No built-in post writes cycles, so no
  program posted with one was wrong. Now each hole of a drilling's path says
  which hole it is, the holder check and the linker keep that, and a cycle
  is posted for a pass of the path only where it is exactly that pass: the
  same place and bottom, the same pecks, called from where the path stops
  coming down at rapid. Anything else is posted as its moves. The program is
  read back against the path's holes, its crossings between them no lower
  than the path's and no higher than the clearance height. So every hole
  after the first is now called from 2 mm higher than before, where the path
  feeds down to it. The drilling's report says which holes were left
  undrilled.

- **Scallop asks nothing from above of a line of its field**
  ([decision 0042](docs/decisions/0042-a-view-of-the-part-along-the-surface.md),
  stage C1). A point of a ring on steep ground is found round the wall at its
  height wherever the ground under it turns steep, by the triangles either
  side of it, each by its own plane; a spine's seeds are the corners of the
  triangles its ring runs through; the mesh holds each drop's own height. On
  `ops_3d` both orders of Scallop lift twice fewer and break four passes at a
  wall where they broke 24; a user's bowl is cut as before.

- **A toolpath keeps an index of its passes**
  ([decision 0046](docs/decisions/0046-passes-that-know-what-they-are.md),
  stage A1). Beside its moves, which are as they were, a path keeps a span for
  each pass: the moves that get the tool to it, its own moves, how it got
  there, and what its strategy said it is, whether closed, how it lies on the
  part, which side its material is on and which area or hole it is in, each
  left unsaid until a strategy says it. Nothing says anything yet, and nothing
  reads it: every program is byte for byte as before. A debug build checks the
  index against the moves wherever an operation's path is planned, kept clear
  of the holder and linked.

- **A fourth job held byte for byte, for what a pass is**
  ([decision 0046](docs/decisions/0046-passes-that-know-what-they-are.md),
  stage 0). The golden jobs covered mostly default settings; the changes that
  will let a toolpath's passes say what they are touch tabs, corner feeds, the
  trims for heights, faces avoided and the holder, and ordering, and none of
  those were covered. `fixtures/jobs/passes.camcraft` covers them on
  `ops_block`, `ops_2d` and `ops_3d`: a facing both ways, a profile with tabs
  round two pockets with floors at two heights, a trace twice round a closed
  edge, an engraving, a drilling whose holder skips a hole, pocket clearing, a
  parallel pulled away and a scallop trimmed for a shank after smoothing, a
  scallop and a parallel between a Top and a Bottom, a parallel avoiding a
  face, a spiral, a radial, a morphed spiral, a flat and two contours smoothed
  and slowed into their corners, one climbing and one both ways. Its programs
  are recorded for Windows and Linux. No program changes. Found on the way,
  and not yet fixed: a drilling posted as canned cycles drills every hole
  picked, the one its holder check left out too, which the simulator never
  cut; no built-in post writes cycles. A test shows it, ignored until it is
  fixed.

- **A plan to move Scallop onto a view of the part along the surface**
  ([decision 0042](docs/decisions/0042-a-view-of-the-part-along-the-surface.md)).
  Scallop's field is measured on a lattice seen from above, whose nodes are
  far apart up a steep wall and one edge apart up an upright one: the bumps
  near where the tool leaves a bulging part and the rings that climb a
  pocket's rim come from that. It moves, in four stages, onto a triangle mesh
  of where the tool rests, its edges about a pitch long along the surface.
  The first is done: a line of the field now lies on the surface it was
  drawn on, each point knowing the edge it crosses, how far along and its
  height there, and laying it no longer works those out again from where it
  is seen from above. Nothing it cuts changes but for rounding, a hundredth
  of a millimetre at most (the decision gives the figures). The second is
  done too: the ground Scallop's field runs on is a mesh of its own, built
  from the grid and its cuts one for one, and the strips, zones, bands and
  spine are found on it by its triangles rather than by the grid's columns
  and rows. Every program it posts is byte for byte as before.

- **What a STEP model exactly is, read where it is asked**
  ([decision 0044](docs/decisions/0044-exact-shapes-from-the-kernel.md), stage
  2). A round edge's centre, snapped to for a work zero, is the file's own
  circle's, and the view names a face by what it is, a cylinder with its
  diameter, a cone with its angle, a sphere, a torus or a spline, where it
  said "curved", and an edge an ellipse or a spline where it said "curve". An
  STL model is described as before.
  A hole to drill goes down
  the cylinders below its rim, so a hole written as two halves is one and a
  drill point or countersink below it is not taken for its wall.
  A face picked for a bore, a
  circular or a thread is the cylinder the file says it is, a boss or a hole
  by which way it faces, and a cone is refused by its angle.
  A 2D cut's boundary snaps to
  the model's own circles and arcs, however few points they are drawn in.
  A picked edge is followed as
  what it is: an arc about its own centre, an ellipse or a tilted arc through
  points of it, so an arc of an ellipse that a circle fitted is no longer cut
  as a circle.

- **A STEP model keeps its exact shapes**
  ([decision 0044](docs/decisions/0044-exact-shapes-from-the-kernel.md), stage
  1). Each face keeps the surface the file puts it on, a plane, cylinder,
  cone, sphere or torus with its size and which way it faces, or what else it
  is; each edge keeps the lines, arcs and other curves it runs along, the
  file's edges matched to the topology's. They move with the model when it is
  placed, and a scale that differs between directions leaves them off. Nothing
  reads them yet: every program and every pick is as it was. The next stage
  moves holes, bores, threads, level arcs and flats onto them, in place of
  shapes fitted to the triangles.

- **The same programs on any number of threads, shown.** A run is given the
  threads it works on (`camcraft_core::threads::Threads`), and every piece of
  its work, each operation's included, is done on them: `camcraft --threads N`
  sets how many; when not given, as many as `RAYON_NUM_THREADS` says where it
  is set, and otherwise every core; and the app keeps one core for its window
  as before. Until now an operation worked out at once with the others
  did its parallel work on whatever pool the process had, so three of the four
  tests that meant to compare a run on one thread with a run on eight compared
  two runs on the same threads. Each test the "determinism" gate runs now works
  on one thread and on eight and holds that it did. New golden tests post the
  two example jobs and a job on `ops_3d` (`fixtures/jobs/ops-3d.camcraft`) both
  ways and hold every program to the SHA-256 recorded for it
  (`bash scripts/golden.sh`, `--record` to record them anew; a plain
  `cargo test` leaves them out for the 50 s they take), and
  `scripts/golden-linux.ps1` runs them in WSL's Linux. Windows and Linux are
  recorded each on their own: their maths libraries round sines, cosines and
  the like differently in the last bit, and the `ops-3d` job's programs and the
  sheet's cut-out move by it
  ([decision 0043](docs/decisions/0043-same-programs-on-any-core-count.md)).
  No program changes.

## 0.11.0 — 2026-11-21

- **camcraft's tests check camcraft's own results.** The tests that held
  camcraft's programs to other software's now hold them to what camcraft's
  own runs recorded: every check passes, nothing gouges, and the lifts, the
  length fed and the simulated stock left are as recorded. The G-code
  programs made by other software, the tests that compared camcraft's
  programs with them and the scripts that drove that software are gone from
  the repository. The documents describe camcraft in its own terms.
  `CONTRIBUTING.md` says how to work on camcraft and the rules every change
  keeps, and `DISCLAIMER.md` says what camcraft does not promise. A new gate,
  "names", in `scripts/check.sh` and `check.ps1`, fails if a tracked file
  names another product.

- **Outside in too, Scallop's innermost rings go round a spine**
  ([decision 0040](docs/decisions/0040-scallop-spine-inside-the-last-smooth-ring.md)).
  A new Scallop starts outside in, and there, with nothing avoided, a user's
  bowl's innermost rings still came to sharp points at both ends of its
  floor: 24 of its rings turned more than 30° over a millimetre. Now the
  rings inside the last smooth ring are the ones inside out lays round a
  spine along its middle, cut in to it, the spine last: only the two
  smallest round the spine turn so sharply. It feeds 41.03 m where 40.43,
  lifting once as before. Inside out is as it was.

- **Scallop's blended rings are counted by their real spacing**
  ([decision 0038, amended](docs/decisions/0038-scallop-rings-blend-into-an-edge-at-a-slant.md)).
  A band's count is how far apart its rings would lie at their widest,
  measured on each triangle of the band, and a triangle lying across a
  ridge of the field, where its rings turn a corner, measured the two
  fronts' mean, shorter than either, as width: on a user's bowl cut outside
  in, the band into the floor's edge was counted 11.88 mm wide where it is
  8.48 at most, 12 rings where 8 do. Now each distance's gradient is taken
  as unit, as a distance's is: it feeds 40.13 m where 40.73, and with nothing
  avoided, inside out, 41.44 m where 41.65, the rings no further apart where
  the tool touches than a stepover. Every other band is as it was.

- **From the boundary in, Scallop's rings start where the level rings below
  them end** ([decision 0041](docs/decisions/0041-scallop-hole-rings-after-what-is-inside.md)).
  Cut outside in, the level rings down the wall below where the tool leaves
  the part go first, and the field's rings started where the first of them
  was found: on a user's bowl the tool lifted from the last level ring and
  went 129 mm across the bowl to it. Now the first ring over the part starts
  nearest where the level rings ended, its seam running on from there, and
  the tool steps up onto it staying down: it lifts once, at the end, where
  twice, and goes 0.08 m at rapid where 0.28. Inside out is as it was.

- **Outside in, Scallop stops at a sharp rim and starts again past it too**
  ([decision 0039](docs/decisions/0039-scallop-zones-at-a-sharp-rim.md)).
  Cut outside in, a user's bowl's rings still crossed its flat rim's two
  edges at a slant and came out in pieces there: 7 rings rolled over each
  edge, and the tool lifted 5 times between the pieces. Now the zones either
  side of each edge are cut from the outermost in, each measured in from its
  outer edges and its rings blended into the one closed edge inside it, the
  strip's border or the floor's edge: one ring touches each edge, and it
  lifts twice, where 7 times, feeding 40.70 m where 39.82, the rings under
  the rim a stepover apart.

- **From the boundary in, Scallop cuts a region's rings round its holes after
  what is inside it** ([decision 0041](docs/decisions/0041-scallop-hole-rings-after-what-is-inside.md)).
  A region with a hole, measured from both its edges, has a ring toward its
  outside and a ring toward its hole at every level, and each level's two
  were cut together, the nearest next: on a user's bowl, cut outside in, the
  tool went back and forth between the two families, lifting 36 times. Now
  the rings round a region's outside are cut before what is inside them and
  its rings round its holes after, from the middle out the other way: it
  lifts 7 times, feeding 39.82 m where it fed 40.52. On the `ops_3d` test
  part, Scallop with the dome avoided lifts 4 times where 3, feeding
  2.9% less, and with only the floor machined 3 times where twice. Pocket
  clearing, flat finishing and inside out are as they were.

- **Scallop's innermost rings go out from a spine, where they came to
  points** ([decision 0040](docs/decisions/0040-scallop-spine-inside-the-last-smooth-ring.md)).
  Inside out with nothing avoided, the rings in a user's bowl were offsets in
  from the rim, and deeper in than the bowl's ends are round they came to
  sharp points at both ends and kept them to the middle: 24 of its rings
  turned more than 30° over a millimetre, the sharpest 162°. Now, going in,
  the last ring with no corner is kept, and inside it the rings go out from
  a spine, a line midway between its two sides, and blend into it: only the
  two smallest rings round the spine turn so sharply, their ends a stepover
  round. It feeds 41.65 m where it fed 40.86, lifting once as before, and
  the simulated stock is left no higher. A round bowl, a pocket with
  corners, outside in, and anything whose band into the last smooth ring is
  refused are as they were.

- **Scallop stops at a sharp rim and starts again past it**
  ([decision 0039](docs/decisions/0039-scallop-zones-at-a-sharp-rim.md)).
  Round a user's bowl, whose flat rim lies between two sharp edges, the
  rings up the inside wall met the rim at a slant, and 11 to 13 of them each
  climbed over an edge onto the rim and dropped back twice a lap: 4 to 9
  crossings at a section did nothing but roll the ball over an edge, its
  contact staying on the edge while its tip rose 3 to 4 mm. Now, inside out,
  where the tool rolls over a sharp convex edge along a strip that runs right
  round, with ground either side, the rings stop where it starts rolling and
  start again where it has rolled over, each of those lines a ring: the rings
  up the wall blend into the first, the rings across the rim start from the
  second, and so on over the outer edge and down the outside. No ring rolls
  over either edge but those two, the tool goes over each once, staying down
  on the seam, and it feeds 41.90 m where it fed 42.87, lifting once at the
  end as before; the simulated stock is left no higher on the wall's top,
  the rim or the outside's top. An edge that runs off the area, or along a
  wall too narrow seen from above, is crossed as before. Where the rim
  breaks the ground into zones whose rings cannot all close, as on a block
  with an off-centre pocket, whose rings from the rim out would end in arcs
  on the block's edge, the ground is cut as one, as it was: the program is
  byte for byte the one before, lifting 3 times.

- **A finish over the part goes across and down to a ring just under the
  last** ([decision 0004, amended](docs/decisions/0004-linking-and-entries.md)).
  Where the next ring starts nearly under the last, down a wall steeper than
  a plunge, the way over the part between them fell at the cutting feed
  further than the cut step, and the tool lifted to the clearance height and
  plunged back onto nearly the same place. It now goes off the ring along
  its lead, across at that height, and straight down at the plunge feed onto
  the next ring's lead, as a profile goes to its ring's next depth. On a
  user's part its scallop lifts 26 times where it lifted 28, and 9 where 12
  without its face avoided, feeding a little less; on the `ops_3d` test part,
  Scallop lifts once where it lifted 12 times, and 5 times
  where 7 with the dome avoided, Spiral once where twice, and Parallel with
  the dome avoided 9 times where 11; the example rail jig's finish lifts 77
  times where 113. The same material comes off. Going across, what the tool
  would cut is measured against its own shape, so a ball beside a steep wall
  is not held off by a wall its side never reaches (a Contour with a ball,
  the dome avoided, lifts 13 times where 15), and the shank and holder are
  kept clear of the material, as on every other link that stays down: a
  ring's next depth was gone down to without asking.
- **Scallop's rings blend into where the tool leaves the part, where they meet
  it at a slant** ([decision 0038](docs/decisions/0038-scallop-rings-blend-into-an-edge-at-a-slant.md)).
  Down a user's bulging bowl that line runs from Z-32.3 to Z-35.7 round the
  bowl, and the rings, a fixed distance from the floor's edge, met it at a
  slant: for thirteen stepovers before it each was cut into arcs, and below
  it the level rings into pieces, each lifted to and from. Now, inside out,
  the ground between the last ring that goes all the way round and that line
  is filled with closed rings that turn gradually from the one into the
  other, as many as the band's spacing, measured, needs, and below the line
  closed rings go down beside the wall to the first level ring, which starts
  half a stepover under the line's lowest point. Every pass from the floor's
  edge to the Bottom is a closed ring and no gap at the six sections is over
  1.1 mm; it lifts once, at the end, where it lifted 26 times, and feeds
  42.9 m where it fed 39.4, a closed ring being as long however thin the band
  is there. Where the band is wider than twice the tool's diameter, or not a
  ring, the rings are cut by the line as before.
- **The line where the tool leaves the part no longer bobs up and down.**
  Its height there, where the tool's widest circle passes the part's widest
  point, jumped by 0.1 to 0.3 mm from one grid cell to the next with the
  part's facets, 673 times round a user's bowl, though the tool touches the
  same place over that height. It now takes the highest height under that
  which rises and falls no faster than the tool ramps: 29 turns, every 5 mm.
- **Down a steep wall Scallop ramps onto the next ring along it whether the
  ring is level or not**, riding above it, where it lifted; after a ring
  ramped onto, the next starts where the tool is rather than back at the
  seam; and the level rings below the field are ramped onto, the first from
  where the field's last ring ended. On the `ops_3d` test part it lifts 3 times
  where 5 with the dome avoided, and twice where 3 with only the floor
  machined.
- Inside out from an inner edge, the line where the tool leaves the part and
  the outer boundary's ring are cut the way the rings before them are; they
  were cut the other way.
- A ring ramped down onto the ring below it is never run backwards: every
  other pair of Scallop's level rings was, climbing the ramp and cutting both
  rings conventional.
- Scallop is less code: one way to read a field at a node, to find the one line of a field at a level, to measure a polyline and to tell which way a ring turns; the spine's part lives in its own module, each step a function; the strip test is split into its pieces, the ground round them and their Euler numbers; and the placing of lines asks the ground itself where a strip is. Every program it writes is unchanged.
- Linking is less code: each way a link is made without lifting (round onto the next pass, over the part, beside it, at a level, across and down) is one function, tried in one order, and what they ask of the part and the material is asked in one place each; every program it writes is unchanged.
- Scallop says when a ring is cut in one place: each line lies on one side of its region, round its outside or a hole, and is cut before what is inside the region where the cut goes on into it; rings that are no region's (a band, the rings below where the tool leaves the part, the rings round a spine) are one sequence each. Every program it writes is unchanged.

## 0.10.0 — 2026-11-20

- **Scallop finishes down to where the tool leaves the part, and up upright
  walls** ([decision 0037](docs/decisions/0037-scallop-to-where-the-tool-leaves-the-part.md)).
  Its field's grid ended a cell short of where the tool leaves the part,
  where the way down falls as a square root, and its area's edge a tolerance
  short of it: down a user's bulging bowl a band round its widest part was
  left with gaps of 2.4 to 3.3 mm between the passes, against 0.97 elsewhere,
  and the ring above it wandered 4.2 mm up and down. Now the grid's cells are
  cut where the ground machined ends, where the tool leaves the part and
  where it leaves a face machined for faces avoided, each found exactly, so
  the rings run right down to that line and the last along it; the level
  rings below start a stepover under its highest point. At the six sections
  measured on that bowl no gap is over 1.1 mm but one of 1.20, where it was
  up to 3.25; it feeds 39.4 m where it fed 38.0, and lifts 28 times where it
  lifted 16: its rings, cut one way, end in arcs on that line, each lower
  down the bulge than the last, and the link from one to the next would
  plunge. Without the floor avoided, cut
  outside in, it feeds 40.1 m where it fed 39.0 and lifts 12 times where it
  lifted 19. Beside an upright wall the tool's path stands upright, and
  where a face avoided meets the wall's foot, as a pocket's floor, the
  wall was left out; the face the tool rises beside now decides, so the
  rings run up such a wall from its foot. The edge of a face avoided is
  found exactly, where it zigzagged by ±6° across a face running smoothly
  into it.
- **A round whose edge stands a little off it reads at 0.01 mm.** STEP import
  is ogeom 0.11.5, which draws the seam it adds round a face with no seam edge
  to the tolerance asked: on 0.11.0 that seam stood 0.09 mm off when the
  face's edge was a file's slop off its surface, and the part was refused.
  Every other part meshes exactly as before. ogeom stays on 0.11: from 0.12 it
  is LGPL-2.1-only, and nothing in a `camcraft` binary is LGPL.
- **Simulating 3D finishing is about ten times faster**: a climbing move's
  samples are swept a row of cells at a time, passing over cells the tool
  cannot come under, leaving the same material bit for bit. Simulating a
  Parallel finish over a pocket and dome took 17.6 s and takes 1.6 s.
- **The tests run faster.** They build camcraft-session, camcraft-import and
  camcraft-post optimised, as the geometry crates already were: two long
  tests ran in 165 s where they took 325. Tests that ran the same job
  share one run, and the determinism gate runs three more tests.
- **Cut by area, adaptive clearing comes to each area where the tool last was
  in it** ([decision 0036](docs/decisions/0036-adaptive-levels-order-and-entries.md)):
  a level starts each area nearest where that area's last pass below ended,
  and a pass that follows one of the same area some passes back in the level
  comes from it staying down, rather than lifting. On a user's part the
  adaptive lifts 14 times where it lifted 19, with 1,395 mm of rapids where
  there were 2,119.
- **Adaptive clearing lifts only where it must**
  ([decision 0036](docs/decisions/0036-adaptive-levels-order-and-entries.md)).
  A way back across what a level has cleared stays down wherever it is no
  longer than lifting out, across and down again would be, not only within the
  stay-down distance; from a level up to the next in its slab, the tool rises
  at the feed beside where it is and crosses at the new level, rather than
  lifting out; and a slab's own level starts nearest where the tool is. On a
  user's part the adaptive lifts 19 times where it lifted 57, with 2,119 mm of
  rapids where there were 5,051, removing the same material.
- **3/8" bits in the System library:** an up-cut and a down-cut spiral and a
  ball nose, each on a 3/8" shank, as T21 to T23, so the first twenty keep
  their numbers.
- **Adaptive clearing cuts by area in an order a machinist would**
  ([decision 0036](docs/decisions/0036-adaptive-levels-order-and-entries.md)).
  By area, each area gets each slab's level and then its fine levels up the
  wall from the bottom, then the next slab down, and is finished before the
  next begins: a pass is the area's most of it is in, where a fine level's
  terrace, outside its slab's area, went to whichever area's box was nearest,
  a channel round an island taking the island's. Levels are spaced evenly,
  the fewest no more than the stepdown apart, so the last is never a sliver
  costing a lap; fine levels up to a flat face are spaced evenly to it, so
  none falls a hair below the flat's own level and leaves the face standing
  alone. A pass that would go round on the spot ends, and material narrower
  than the tool is taken in passes along it, a sliver in one: on a user's part a
  third of the program's lines had been a pass going round an octagon a
  quarter of a millimetre across. The helix into a closed area is never made
  smaller than half the tool less its corners, where it went down to a quarter
  of its size; where not even that fits, the area is ramped into back and
  forth along its middle at the ramp angle, rather than left. A fine level
  starts nearest where the level below it ended. On the user's part the
  program is 109,213 lines where it was 169,671, removing the same material,
  with a lift and 185 mm of rapids fewer.
- **Scallop cuts every slope, as one family of rings**
  ([decision 0035](docs/decisions/0035-scallop-over-every-slope.md)). Its
  passes no longer leave ground steeper than a plunge to rings round the
  walls: on steep ground each point is found round the wall at the height the
  field puts it at, so the rings stay a stepover apart along the surface up
  and down walls, upright ones included. Below where the tool last rests on
  the part from above, as down a part's upright outside, level rings a
  stepover apart finish it to the Bottom. The edge of a face avoided is an
  edge of the rings, laid anew round what is avoided, instead
  of being laid across it and cut out of it; inside out, where the ground has
  a hole or a face avoided in it, the rings start along that edge and grow
  outward.
  Each closed ring starts on one straight seam, and the rings are cut in the
  field's order, not reordered for travel, each piece a height or a face
  avoided cuts one into taken from its nearer end. A link from a pass beside
  a wall, below where the tool would rest from above, to the next now stays
  down where the way between is clear of the part, which joins the rings round
  the walls of Parallel, Spiral, Radial and Morphed Spiral too: on `ops_3d`,
  unroughed, they lift 4, 47, 3 and 111 times where they lifted 40, 83, 40 and
  147. There Scallop lifts 12 times, taking the field's regions in its own
  order, and with only the floor machined 3 times, where it lifted 12. CC211
  is no longer raised.
- **The finishes over the part come straight down onto a pass and cut the
  nearest next**
  ([decision 0034](docs/decisions/0034-entries-and-order-of-the-finishes-over-the-part.md)).
  Parallel, Scallop, Spiral, Radial and Morphed Spiral no longer ramp into a
  pass: the tool comes straight down at the plunge feed, onto the vertical
  lead where it is clear of the material, as Pencil, Project and Morph
  already did, and they have no ramp settings. Spiral, Radial and
  Morphed Spiral cut the nearest pass next, as Parallel does; unticking *Reorder passes* cuts them in the
  order laid out. Where an operation cuts both ways (Parallel always,
  the others with direction both ways), a pass is taken from its nearer end;
  asked to cut one way it is cut as laid. A new Spiral and Morphed Spiral cut
  both ways, and a new Flat comes straight down onto each ring; its ramp
  along the ring is a choice on its *Linking* tab. On `ops_3d`, Spiral lifts
  twice where it lifted 71 times, and with the dome avoided 8 times where it
  lifted 121.
  A job file reads as before: ramp settings on these finishes are not read, a
  Spiral or Morphed Spiral that leaves its direction out climbs, and a Flat
  that leaves its entry out ramps.
- **Faces machined and avoided**, on every 3D finish: Parallel, Scallop, Spiral, Radial, Morphed Spiral, Pencil, Project,
  Morph, Contour, Ramp and Flat
  ([decision 0033](docs/decisions/0033-surface-groups.md)). In the job file,
  `[setup.operation.surfaces]` says whether the model is machined or avoided,
  and each `[[setup.operation.surfaces.group]]` is picked faces, machined or
  avoided, with a radial and an axial offset of its own added to the stock to
  leave. In the app, on an operation's Geometry tab, the model is set to
  machine or avoid, and groups of picked faces are each machined or avoided
  with their own radial and axial offsets, tinted in the view. The tool meets
  each group grown by its offsets and rests on whatever is highest; a pass is
  kept where it touches a face machined, and cut out, not lifted over, where it
  touches only faces avoided. A link that would stay down on or beside a face
  avoided lifts. CC111 fails a program that comes within an avoided face's
  clearance. Where the tool touches a face machined and one avoided at once,
  Parallel, Scallop and Spiral stop and Contour and Ramp keep the ring there;
  at an avoided face's clearance the tool lifts. Refused: groups on
  roughing, 2D operations and drilling, a face in two groups, the model
  avoided with nothing machined, and a V-bit or chamfer mill where anything is
  avoided. A roughing before such a finish still cuts beside the faces
  avoided. `camcraft post` cannot pick faces. An operation with no groups is
  cut as before.
- **The operating system's own file dialogs** in the app, in place of one drawn
  inside it ([decision 0032](docs/decisions/0032-native-file-dialogs.md)):
  Explorer's on Windows, the desktop's file chooser through the XDG portal on
  Linux, and the open and save panels on macOS, which sort, search and list
  recent files. Each kind of file (jobs, models, machine profiles, tool
  libraries, the folder posted into) starts in the folder it was last picked
  from, remembered between runs; Save As starts at the job's own file, and
  finding a missing model where it was. A job saved under a name without
  `.camcraft` is given it, and the app asks before replacing a file of that
  name, which the dialog did not ask about; a job opened from a file named
  otherwise is saved back to it. On Linux a dialog needs a file chooser portal
  or `zenity`: with neither, none appears, and that looks like Cancel. The
  dialog is not drawn in the app's theme.
- **A boundary or outline set to picked faces and edges starts picking at
  once** when nothing is picked yet. Before, the view waited for **Select in view…** on the Faces or
  Edges card to be pressed, and the operation failed to generate meanwhile.
- **An operation's status line wraps beside its button.** A long reason for a
  failure ran under **Try again** and was cut off.

## 0.9.0 — 2026-11-15

- **Sheets that arrange their parts**, a third kind of stock
  (`kind = "arranged"`) in the job file and the app's stock panel
  ([decision 0031](docs/decisions/0031-arranged-sheets.md)). A sheet of a size
  you give, at a corner of its own, lays its parts out on itself by their true
  shape seen from above, holes and all, and lays them again whenever a part,
  the sheet or a setting changes; where they stand is never written down.
  Spacing and border (10 mm each to start), the turns a part may take (none, a
  half turn, quarter turns or a step), the corner packing starts from, the axis
  it is used up along, and the face the parts stand on. A part can ask for up
  to 1000 copies and have a grain of its own; a smaller part stands in a larger
  one's hole. A model is one body and each copy a turn and a move of it, so a
  face or hole picked once is cut on every copy. Every layout is checked
  exactly before it is used. CC109 fails a sheet that leaves a part out, CC110
  a part standing above or below its sheet, and CC225 says which parts on a
  sheet a setup does not machine; `camcraft job` logs where each copy stands.
  Fifty mixed parts at a 15° step on a 2440 by 1220 sheet are laid in about a
  second on four threads. Parts may stand up to a quarter of the spacing
  further apart than asked; there is one sheet only, so parts with no room are
  reported, not put on another; no part can be placed by hand; and neither a
  work zero nor a Morph's curves can be picked on a part of several copies.
  `examples/sheet.camcraft` lays three copies of one part and two of another on
  a board and cuts them out.
- **Morph**, a new 3D finishing strategy (`strategy = "morph"`) in the
  job file and the app's 3D menu
  ([decision 0030](docs/decisions/0030-morph.md)); with it the app's menus
  list no operation as planned. Passes between
  two curves picked on the part, both open or both closed, each a step of the
  way from the one to the other, as many as keep each point of one within a
  stepover of its match on the next, dropped onto the part within the
  boundary. Direction (both ways, one way, other way), the stepover and the
  slopes.
- **Project**, a new 3D finishing strategy (`strategy = "project"`) in
  the job file and the app's 3D menu
  ([decision 0029](docs/decisions/0029-project.md)). Edges picked on the part,
  open or closed, each seen from above and dropped onto it, the tool run along
  where it rests there, within the boundary, in the order picked. Direction
  (both ways, one way, other way), axial offset and the slopes.
  A strategy whose picks are the curves it follows can no longer be given
  them as its boundary too.
- **Pencil**, a new 3D finishing strategy (`strategy = "pencil"`) in
  the job file and the app's 3D menu
  ([decision 0028](docs/decisions/0028-pencil.md)). The tool run along where
  it touches the part in two places at once: the foot of every wall it
  reaches and every crease between faces that meet sharper than the
  bitangency angle, each point where the tool rests dropped onto the part.
  Direction (both ways, one way, other way), bitangency angle, overthickness
  and number of stepovers.
- **Radial is no longer refused where a spoke stops short of the middle.**
  `camcraft post fixtures/step/ops_3d.step --strategy radial --stepover 0.5`
  ended "the arc to … is not a usable arc from where the path is", and wrote
  nothing. A spoke broken on its way in, and the next one out from the
  middle, lie in line, a micron or two apart by rounding; the link between
  them was made a half turn that wide, which is no arc. Passes in line, no
  further apart than the tolerance, are now joined by the straight line
  between them. No program was written wrong: the operation was refused.
- **Operations that are not planned are gone from the app's 3D menu**, where
  they were listed greyed as not implemented yet.

## 0.8.2 — 2026-11-14

- **Ramp**, a new 3D finishing strategy (`strategy = "ramp"`) in the
  job file and the app's 3D menu
  ([decision 0027](docs/decisions/0027-ramp.md)). Contour's rings, gone down
  wall by wall without stopping: each wall entered from the level above its
  top ring along that ring, once round it there but on the first wall,
  then down to each ring below with the tool on the part at every height
  between, a stepdown each time round the longer of the two rings and no
  steeper than the ramp angle, and once round its foot. Direction, flat areas,
  the slopes, the stepdown and the ramp angle; it lifts to the retract height
  between walls.
- **A part for the 3D finishing operations to come**,
  `fixtures/step/ops_3d.step`: steep and drafted walls, a rounded edge,
  concave fillets, sharp inside corners and a dome.
- **The example job's programs are written again.** `camcraft job
  examples/rail-jig.camcraft --out DIR` refused its roughing since 0.7.0 at
  the latest: "does not read back to its path". The program was right and
  the check was wrong. Where a path holds moves shorter than the check's
  tolerance one after another, as the rings of a pocket do where two corners
  all but meet, the check took each as reached before reading its line, then
  took the lines when they came for the move after. It now takes a line to a
  place the path has just been for what it is. The release's own test of
  each archive now writes the example's programs, which it never did.
- The determinism gate ran one of its six tests: the other five were named
  without their whole paths, and matched nothing. All six ran in the test
  gate all along. The gate now fails unless as many run as it names.
- 0.8.0's operations are less code: what they did each their own way, their levels, leads, order and picks, is shared, and so is their tests' set-up; every program they write is unchanged.

## 0.8.1 — 2026-11-13

- **OpenCascade is gone from the repository.** It was the STEP reader before
  ogeom, kept behind `camcraft-import`'s `opencascade` feature to cross-check
  ogeom against. The feature, its test, `vendor/` (the patched bindings) and
  the `--opencascade` gate are deleted
  ([decision 0001](docs/decisions/0001-step-backend.md)). Nothing in the
  repository is LGPL now, nothing needs cmake or a C++ compiler, and the
  crates no longer carry a dependency patched in by path. No release build
  ever included it.
- **A solid that is ogeom's already loads without a file.**
  `camcraft_import::native::load_shapes` takes shapes held in memory, and
  `load_native` the same written in ogeom's native format, and gives the
  body a STEP file of them would: every face meshed to the tolerance,
  measured against its surface and kept as a face. For programs built on
  ogeom that use camcraft's engine, as
  [PrintCAD-cam-wb](https://github.com/gilbertorconde/PrintCAD-cam-wb) does,
  whose copy of the engine had this first.
- **The app says why the graphics device was lost.** When a driver gives up
  (reset, out of memory, or an error it does not name), the window cannot
  draw again, and the app used to end with a panic about a staging buffer
  that said nothing of the cause. The driver's own words, and the adapter
  they came from, are now written to the terminal first.
- The README's picture of the app is the app as it is now.

## 0.8.0 — 2026-11-13

- **Eight more 2D operations**, each a new strategy in the job file and
  the app's 2D menu:
  - **Bore** and **Circular** ([decision 0022](docs/decisions/0022-bore-and-circular.md)):
    holes and bosses picked by their round walls. Bore goes down a helix, by
    pitch or ramp angle; Circular level by level, each pass down its own lead.
    Stepovers, finishing passes, repeat, leads and lead to center, climb or
    conventional.
  - **Slot** and **Trace** ([decision 0023](docs/decisions/0023-slot-and-trace.md)):
    Slot cuts a closed slot along its middle, ramping back and forth along
    its whole length from the ramp clearance height, then once along the
    floor; a tool narrower than the slot leaves the walls.
    Trace follows picked edges, on the curve or to its left or right, with
    axial offset, pass extension, maximum angle and multiple depths.
  - **2D Chamfer** and **2D Adaptive Clearing**
    ([decision 0024](docs/decisions/0024-chamfer-and-2d-adaptive.md)):
    2D Chamfer breaks picked edges with a V-bit or chamfer mill, to a width
    asked or along a chamfer the model has, and the checks hold the chamfer
    asked as cut on purpose: anything deeper is still a gouge. 2D Adaptive
    clears a 2D pocket's areas with adaptive's engine, islands and open
    pockets too.
  - **Engrave** ([decision 0025](docs/decisions/0025-engrave.md)): a V-bit's
    flank on a shape's outline, round a wide shape at depth, along the
    middle of a narrow one, and up into its sharp corners.
  - **Thread** ([decision 0026](docs/decisions/0026-thread.md)): a thread
    milled in holes picked by their walls, with a single-profile thread
    mill: down the centre, a helical lead onto the thread, the helix at
    the pitch from the bottom to the top, and back to the centre. Pitch,
    pitch diameter offset, right or left hand, climb or conventional,
    multiple passes. The thread cut into the wall is held by the checks
    as cut on purpose. The helical lead carries the thread's slope
    below a blind hole's floor: the run says how
    far (CC224) and the part check refuses it until the Bottom is raised
    that much or the leads are levelled.
- **A thread mill** is a kind of tool (`thread-mill`), with its pitch and
  profile angle, in the tool library and editor and read from a tool
  library's CSV.
- **Operations still to come are in the menus**, greyed out, saying "Not
  implemented yet".
- **[PROGRESS.md](PROGRESS.md)** says where camcraft stands, feature by
  feature: done, partial or not started, with what each lacks. It replaces
  `STATUS.md`.
- **A ramp round a whole circle is a helix.** Where a pass was one arc all
  the way round, a tool pocketing a hole not much wider than itself, the ramp
  down onto it went straight down into the material. It now goes round the
  circle as it falls.
- New checks: CC218 (a bore or circular left a core standing), CC219 (a slot
  wider than the tool, its walls left), CC220 (stretches of a trace steeper
  than its maximum angle left out), CC221 (stretches of a 2D chamfer lifted
  to keep its clearance), CC222 (a bore's passes past a hole's middle left
  out), CC223 (an engraving cuts into the part), CC224 (a thread's lead goes
  below a hole's floor).

## 0.7.0 — 2026-11-11

- **A Theme setting**, in Settings and **View → Theme**: *System* (the
  desktop's theme on Omarchy, as before), *camcraft*, the 23 themes Omarchy
  ships, light and dark, bundled, or any palette of your own in Omarchy's
  `colors.toml` format dropped into camcraft's themes folder, an Omarchy
  theme's folder as it is ([decision 0018](docs/decisions/0018-themes.md)).
  A palette of your own is watched, so editing it shows at once.
- **Generating is about twice as fast** on a large adaptive job: the serving
  tray from 198 s to 93 s, the regression job from 152 s to 96 s, and Shaft
  and Holder's avoidance from 135 s more to under 10. Adaptive grew the
  material round the tool by its radius before each pass, a jagged outline
  folding over itself many times; it is simplified first now, to the
  tolerance passes start to. Adaptive's steps read only the edges near them,
  its levels' forbidden regions are worked out together, the holder's are
  grown as loosely as its clearance allows, and the drop-cutter tries the
  highest triangles first and stops once the rest are lower.
- A lone cell of the simulated material standing into the shank, a crumb
  narrower than the grid can resolve, no longer fails the shank check.
- **A blind hole is drilled to its floor.** A hole picked by its top rim alone
  went down to the operation's Bottom height, which starts at the part's
  bottom, so a blind hole was drilled through the part (and refused by the
  material check, CC107). Each hole now goes to its own bottom, where its round
  wall ends; a Bottom height set
  still takes every hole there.
- **New 2D pockets and contours start differently**
  ([decision 0020](docs/decisions/0020-defaults.md), amended): one pass to
  the bottom, Multiple Depths off, where a new 2D pocket stepped down 0.6 mm
  a level; a 2D pocket leaving 0.5 mm each way; and a 2D contour straight
  down onto its lead, Ramp off, where it helixed down at 2°. These are how
  new operations start; saved jobs keep theirs. Face's pass extension is now
  to the tool's centre: a saved job's runs a radius shorter at each end, and
  one that leaves it out stops just clear, as before.
- **`camcraft compare`** cuts another G-code program from the same stock and
  compares it with camcraft's own: it runs a setup, cuts each other program
  from the material camcraft had before that operation, with the same tool,
  and compares what the two programs do and the material each leaves, column
  by column and against the part. The other program is read as Masso, Haas
  and Centroid read one, the motion before a drilling cycle in force again
  after `G80`; camcraft's own are still held to RS274/NGC's stricter reading,
  so they run on either.

## 0.6.0 — 2026-11-05

- **The whole tool is checked**, not only what cuts
  ([decision 0021](docs/decisions/0021-shank-and-holder.md)): its neck,
  shank, and holder, or the spindle's nose where it has none, are swept
  through the part and stock with every move, and meeting them fails the
  checks (CC108) with how far out of the holder the tool would have to be. A
  setup names its machine (an 80 mm ER20 spindle, or an ISO30, BT30 or ISO20
  ATC spindle); a holder's segments can taper, and **Standard…** puts an ER
  nut, a BT30 holder or an ISO30 ER16 to ER32 holder on a tool. Playback and
  the tool's drawing show the whole of it.
- **Shaft and holder** on each 3D operation and drilling:
  off, as before; pull away or trim, finishes lifted or cut out where the
  rest of the tool would meet the part or stock, levels kept to where it
  clears, links lifted over the material by it, and holes it cannot reach
  not drilled; or fail.
- **New defaults for new operations**
  ([decision 0020](docs/decisions/0020-defaults.md)), as expressions where
  they follow the tool: pockets step down
  `Math.min(tool_fluteLength * 0.75; tool_diameter * 0.1)` and profiles three
  quarters of the flutes, flat steps over 0.3 of the tool and facing 0.7 of
  its flat with passes running half a tool past the stock, adaptive blends
  corners tighter than a tenth of the tool and lifts 0.2 mm between passes,
  plunges are a third of the cutting feed and ramps the plunge feed, and the
  clearance height is 10 mm above the retract. Feed optimisation slows at
  25°, within a twentieth of the tool, from a fifth of it before, and a 2D
  pocket's helix is 0.95 of the tool less its corners across, no less than a
  quarter of the tool: both for saved jobs too, where they leave them out. Otherwise a saved job reads as it did.
- **Undo, made whole** ([decision 0019](docs/decisions/0019-undo.md)): what an
  edit's expressions work out undoes with it, where undoing a tool's diameter
  used to seem to do nothing; each field typed into is its own step; the Edit
  menu says what it undoes (*Undo stepover of rough*), and undoing shows where,
  the operation selected and the setting's tab open; Ctrl+Y redoes; and the
  tool library has undo, so a tool or folder deleted there comes back.
- **Stepovers and stepdowns start as expressions**: a
  new operation's follows its tool, and a number typed over one, or a preset's,
  takes its place; ↺ brings the expression back.
- **Generating starts when a value is entered**, without the mouse having to
  move.
- **No pause after each run on a long program**: the replay the cut stock and
  playback are drawn from is built off the window's thread, from toolpaths now
  shared rather than copied.
- **Pocket clearing cuts rest material on walls at every level**: material
  an earlier operation left thicker than this one's stock to leave was only
  cut at the bottom level, where the shank then rubbed it. **Adaptive leaves
  walls to the tolerance**, not twice it.
- Plainer hints in the Show panel and on expressions.

## 0.5.0 — 2026-11-05

- **The cut stock while setting up.** Part or cut stock at the top of the Show
  panel, or M, shows the stock as the selected operation leaves it, or the
  whole setup with none selected, and follows each edit as it is generated.
- **Omarchy's theme, followed**: on Omarchy the window is drawn in the
  desktop's theme, light or dark, and changes with it as soon as it is
  switched. Moves, picks, the material and ok, warning and error keep their
  colours ([decision 0018](docs/decisions/0018-themes.md), which plans the
  rest: a light theme, following the system's light or dark, palette files).
- **Expressions**: any number of an operation's can be worked
  out from the tool and its other settings, `tool_diameter * 0.4` or
  `Math.min(tool_fluteLength * 0.75; tool_diameter * 2.5)`, with ƒx beside it,
  and follows a new tool. Saved in the job file beside the number.
- **Times in the tree**: each operation's estimated machining time beside it,
  and the setup's total beside the setup. The table of
  passes and volumes under the tree is a one-line verdict now.
- **Adaptive's starting values follow the tool**: an optimal load
  of `tool_diameter * 0.4`, and for adaptive and pocket clearing a stepdown of
  `Math.min(tool_fluteLength * 0.75; tool_diameter * 2.5)`, set as the tool is
  chosen, as the stepover already was.
- **A setting that only counts while another is on hangs under it**, indented
  with a guide down its left: slot clearing under machine cavities, the
  minimum stepdown under flat areas, the shallow area settings, a helix's
  diameter, leads, reversing under reordering, and each ticked group's rows.
- **Adaptive clearing gets rest machining**, from the operations before
  it in the setup, each swept exactly with the tool it was cut with, and its
  *Ignore stock less than*.
- **And its minimum cutting radius, machine cavities and order by area.** A
  minimum cutting radius blends every sharper inside corner, leaving it for a
  smaller tool; machine cavities unticked leaves the pockets it could only go
  down into; by area clears each pocket all the way down before the next.
- **Adaptive stays down round what stands between passes**, through what it has
  cleared, rather than lifting wherever the way straight is blocked.
- **Adaptive has no Deepest step cut**: its passes stay on
  their levels.
- **Better help for adaptive's Passes tab**: sketches for fine stepdown, flat
  areas, deepest step cut, both ways, minimum cutting radius and machine
  cavities.
- **Adaptive machines shallow areas**: where the levels leave a
  terrace wider than the most asked, levels are added between, cutting only
  there. On a serving tray the scallop finish after it takes 15% less.
- **And more of adaptive's settings**: flat area detection finds
  peaks too, with a minimum stepdown, and a minimum axial engagement leaves out
  levels that would only skim; slot clearing cuts a slot along a pocket's middle
  before clearing out from it; and on the Linking tab, the stay-down level,
  stay-down clearance and lift height.
- **Smoothing**, on every operation but drilling: runs of short
  moves fitted with arcs and longer lines within a tolerance, before linking,
  so what is simulated and checked is the program. On a serving tray the
  adaptive program went from 34 MB to 6 MB, and 1.3 million lines to 181,000.
- **Smoothing fits helices**, about Z: a ramp round a ring is a few arcs
  falling as they turn, rather than lines.
- **Feed optimisation**, on every operation but drilling and
  adaptive clearing: cuts slowed into and out of sharp corners and round tight
  arcs, only those turning into the material unless asked.
- **Generating keeps more of what it worked out.** An operation unchanged
  itself after one that changed links its passes again over the new material
  rather than finding them again; passes are kept by what they were found
  from, so an edit undone or an operation moved finds them too; a kept
  operation's material is put back rather than cut again; and a run takes the
  setup as the window laid it out, with the part's index and surface built
  once. On a serving tray, a finish's edit undone takes 6 s where it took 21.
- **Every program is read back before it is written**, as a controller would
  read it, and refused if it does not cut the path it was posted from. Until
  now only the tests did this.
- **The stock's underside is no longer shaded** by what is cut in its top, in
  playback seen from below.
- **Renaming or removing a model follows fixed-size stocks too**: a stock of a
  fixed size placed against a model kept the old name.
- **A failure in ordering, smoothing or feed optimisation names the operation**
  it happened in.
- **A link staying down keeps clear of the material** between the passes it
  joins, where it could come a tenth of the tool into it.

## 0.4.0 — 2026-11-04

- **Toolpaths show as they are worked out.** Each operation's passes are drawn as
  its strategy finds them, in a quieter green than a cut, until the operation is
  made and its real toolpath replaces them.
- **Every 3D finish finishes the walls.** Parallel, spiral, radial and morphed
  spiral leave ground steeper than a plunge to rings round the walls, as scallop
  does ([decision 0014](docs/decisions/0014-walls-for-every-finish-over-the-part.md)).
  On a serving tray each now leaves 11 columns more than 1 mm above the part,
  where it left between 1,263 and 7,690. A slope range that stops short of
  vertical turns it off. The rings have a level at each flat face, so a floor
  beside a wall is finished too: the router jig's finish leaves 7,898 columns
  more than 1 mm above the part, the tallest 2.5 mm, where 0.3.0 left 11,806
  and the tallest 52 mm.
- **Roughing large parts is faster.** Adaptive keeps the material grown by the
  tool tile by tile: on the tray the slowest level went from 190 s to 80 s, and
  the roughing from 246 s to 153 s.
- **Fixed:** a pass that measured itself engaged while taking nothing could run
  to its level's step limit and leave the rest of the level uncut; it now ends
  once it takes less than a sliver over a tool's width.
- **Fixed:** a stay-down link could climb a wall from a ring round its foot,
  where nothing is under the tool, through a convex corner of the part.

## 0.3.0 — 2026-11-03

- **Toolpaths generate by themselves** as editing settles, keeping what still
  stands; operations that read the part alone are worked out at once; a change
  stops only the operations it touches; Stop, and a setting to turn it off
  ([decision 0013](docs/decisions/0013-generating-by-itself.md)).
- **Each operation shows as it is made,** with how far each has got in the tree
  and the operation's panel.
- **More for finishing a curved part:** adaptive's fine stepdown; a Top
  and Bottom on every 3D finish; finishing ramped into; scallop leaving its steep
  ground to rings round the walls; contour keeping rings along a boundary; a
  short open pass ramped into back and forth.
- **The app:** no freeze adding a 3D operation to a large part, or on Save As;
  every input shows and resets its default; typing `.0` no longer completes
  early; a tool import says in full what it skipped.

## 0.2.0 — 2026-10-14

The first release: the desktop app and command line, STEP and STL import,
adaptive and pocket roughing, parallel, scallop, contour, flat, spiral, radial
and morphed spiral finishing, 2D profiles, pockets, facing and drilling, tool
libraries with presets, several setups a job, simulation of every program
against the stock, playback, and posts for Masso, Centroid and GRBL.
