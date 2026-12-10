# 0053 — How a machine moves

**Status:** decided, 2026-11-25 · **Milestone:** 0.13

## Question

A run said how far each operation feeds and the app timed it as length over
feed, rapids at an assumed 5000 mm/min. A router does not cut at the feed a
program asks for. It speeds up and slows down at what its axes can do, slows
for every corner, and on a pass made of short moves that turn a little each,
as clearing and finishing passes are, it may never reach the feed at all.
The time a program really takes, and the speed the tool really moves at
where it cuts, follow from how the machine moves, which nothing in a job
said. The speed on each move is what the chip a tooth takes depends on, so it
is the first thing a model of the tool's load needs. What must a machine say
of how it moves, and how is a path timed on it?

## What was known

- **What controllers hold.** GRBL: each axis's top rate and acceleration, and
  a junction deviation, constant acceleration and no jerk. LinuxCNC: each
  axis's top velocity and acceleration, and a look-ahead depth. Klipper: a
  top velocity and acceleration, Z's apart, and a square corner velocity, a
  rule of the same kind as GRBL's.
- **A planner that fits a real router.** The owner's run-time simulator, in a
  project of his own, reads a posted program and plans it as GRBL's planner
  does: each move a trapezoid of speed between what it can enter and leave
  at, corners at what a junction deviation allows, arcs no faster than
  their acceleration holds the tool on them, acceleration shared out along a
  move from each axis's own. Fitted to timed runs of his router, it came
  within 0.1% of a 2 h 20 min 3D job, never more than 2.3% off along the
  way, and within 1.6% of an 8 min flattening pass.
- **Its figures are not the controller's.** The router's controller has every
  axis at 500 mm/s²; its runs fit 700, with a junction deviation of
  0.006 mm. Its planner takes corners more briskly than GRBL's rule does, and
  the fit makes up for it. A figure set on a controller misleads; one fitted
  from a run does not.

## Decision

**A machine may say how it moves**, in the job's copy of it, as all three
figures or none ([jobs.md](../jobs.md#how-a-machine-moves)):

```toml
[machines.router.motion]
top_speed = [15240.0, 15240.0, 7620.0]   # X, Y, Z, mm/min
acceleration = [700.0, 700.0, 700.0]     # X, Y, Z, mm/s²
junction_deviation = 0.006               # mm
```

The figures are what the machine does, best fitted from a timed run, not
what its controller is set to; there is one set of them, since nothing yet
needs the controller's as well. The guide gives the owner's router's as an
example to copy, not a default: no machine is built in with figures, and the
built-in spindles say nothing of how a machine moves. The figures are in
millimetres, whatever a program is posted in, and each must be above zero
but the junction deviation, which may be zero, where every corner is taken
from a stop.

**A machine that does not say means what it meant**
([decision 0047](0047-a-saved-job-keeps-its-meaning.md)): no motion, and
every report as before. A machine left out as before reads as `motion: None`,
so the format stays 1 and its defaults were recorded again; the record
holds a probe of the motion too, with its three keys.

**The planner is camcraft's own**, written from the owner's design
(`camcraft_core::path::motion`), and plans a toolpath, not a program: the
moves a program is posted from, with their roles and feeds.

- Each move goes no faster than the most it may: its feed, or for a rapid the
  top speed along it, held to what each axis can do along its direction, the
  axis that reaches its own first setting it. Acceleration along it is
  shared out the same way. A feed faster than the axes go is taken at their
  top speed, and said (CC237); the program asks for it as written.
- Round an arc, each axis is held to the most it moves at anywhere on the
  circle, and a helix's rise to the axis it rises along; and the speed is no
  more than the plane's acceleration can hold the tool on it, v²/r. The
  owner's simulator held a helix to its linear axis's whole top speed; here
  it is held to its share, which is what the axis does.
- A corner takes GRBL's rule at the slower of its two moves' accelerations,
  no faster than either move may go: straight on is no limit, straight back
  a stop.
- One pass back from the end and one forward from the start, at rest at
  both, settle the speed between every two moves; each move's time is its
  trapezoid. A move that goes nowhere takes no time and keeps the direction
  the tool was going.
- An operation is timed from where its path starts to its end. Its program
  starts with a tool change and the moves that bring the tool to that start
  from wherever the change left it, which are not timed, nor the change.

It allocates the result and nothing else, and adds in order, so its times
are the same on any core count.

**For stage 2**, `Planned::speed_at(i, t)` is the speed a fraction `t` along
move `i`, by distance, and `Reached` holds each move's entry, exit, most
and acceleration, from which the speed anywhere along it follows.

**What a user sees.** With motion given, each operation's line in the run's
report says its time at the feeds asked and on the machine, a line says the
setup's, and the checks note an operation whose cuts go at under 80% of the
feed asked on average, saying what share of their length goes at under half
of it (CC236). The app's times, in the tree and on the playback clock, are
the machine's, the time at the feeds asked in their hover.

**What the time covers**, said in the report's lines and the guide: each
operation from where its path starts, at rest, to its end. Not the tool
change before it, nor its first approach from wherever the change leaves the
machine, across and down to that start: where the machine is then is the
controller's. A controller's clock reads a second or two longer for each
operation, and longer by its tool changes.

**The app edits the job's machine itself**, under *Machine* on a setup's
*Post* tab, as a *Motion* group that every setup cut on that machine shares.
(Since [decision 0077](0077-jobs-follow-their-libraries.md) a machine, how it
moves too, is edited in the machine library only, whose *Motion* tab is this
card, and the job's copy follows it.)
Until it is given the group says times are length over feed; it is given by
picking a kind of machine to *Start from*, whose figures fill its fields, in
the app's units (in/min and in/s² in inches), to be replaced with the
machine's own. Nothing is invented without a pick, and no maker's machine is
built in: each kind's figures are those published for one machine of that
kind, to start from.

| Kind | Top speed X, Y, Z (mm/min) | Acceleration X, Y, Z (mm/s²) | Junction deviation (mm) | Source |
|---|---|---|---|---|
| Light belt-driven hobby router | 8000, 8000, 500 | 500, 500, 50 | 0.02 | the settings a new X-Carve 500 mm reports, belts across and a screw in Z, as an owner posted them on its maker's forum (Inventables community, "X-carve Grbl Default Settings - 500mm", `$110` to `$122` and `$11`) |
| Hobby router with lead screws | 4000, 4000, 3000 | 750, 750, 500 | 0.01 | the maker's published defaults for the LongMill (Sienci Labs, "EEPROM Settings - LongMill CNC", `$110`–`$112`, `$120`–`$122`, `$11`) |
| Desktop router with ball screws | 5080, 5080, 5080 | 1524, 1524, 381 | 0.01 | the maker's published kinematics of the Tormach 24R (Tormach knowledge base, "Machine Kinematics": 200 in/min, 60, 60 and 15 in/s²); it gives no corner figure, so the junction deviation GRBL's guide to its settings gives as usual ("Grbl v1.1 Configuration", `$11`) |

No industrial router is listed: no maker's published per-axis acceleration
for one was found to cite. The guide says how to copy a controller's own
settings in, and that a timed run fits them better.

### Amended 2026-11-27: the kinds named apart, with examples

Asked which kind was their own router, the owner could not tell: the list
showed three names and nothing else, and their router, a ball-screw gantry
router, was none of them; the nearest by name, the desktop one, goes a third
as fast. Asked whether the kinds should name real machines, they chose
**generic names with examples**. So:

- **Each kind is named for how the machine is built and driven**, so a
  person knows theirs by looking at it, and no two names read alike.
- **Each names examples**: the machine its figures are from, said as an
  example of the kind, and others only where their maker's own page says
  they are built that way. No figure is called a maker's specification
  unless it is the maker's published setting.
- **A fourth kind**, a fast ball-screw gantry router, with the router's
  figures this record was fitted to above, said to be fitted from timed runs
  of one and not its controller's settings.
- **The app lays the kinds out to compare** before one is chosen, lightest
  built first: each one's name, its examples, its top speed and
  acceleration across and in Z in the app's units, and where its figures
  come from in a few words. After one is chosen, while its figures are still
  the kind's, the card says which kind they started from and that they are a
  start: put in the machine's own, from its controller's axis settings, and a
  timed run fits them better.

| Kind | Top speed X, Y, Z (mm/min) | Acceleration X, Y, Z (mm/s²) | Junction deviation (mm) | Examples, and where each is from |
|---|---|---|---|---|
| Light router driven by belts | 8000, 8000, 500 | 500, 500, 50 | 0.02 | the X-Carve, whose figures these are (as above); its belts on X and Y from Inventables' "X-Carve vs X-Carve Pro"; the Shapeoko 4's belts from Carbide 3D's "Shapeoko 4" post |
| Router driven by lead screws | 4000, 4000, 3000 | 750, 750, 500 | 0.01 | the LongMill, whose figures these are, its original controller's defaults (as above, a page that says so); its lead screws on all axes from Sienci Labs' LongMill MK3 page |
| Fast gantry router with ball screws | 15240, 15240, 7620 | 700, 700, 700 | 0.006 | the Onefinity Elite, whose figures these are: its top speeds its controller's, 600 in/min across as its maker gives its rapids ("Onefinity Gen 2 Elite CNC Router"), its acceleration and junction deviation fitted from timed runs of one, not what its controller is set to (500 mm/s²); its ball screws on every axis from Onefinity's "Introducing the all new Gen 2 Elite Series". The Shapeoko 5 Pro's ball screws from Carbide 3D's "Introducing Shapeoko 5 Pro"; the AltMill's from Sienci Labs' AltMill page |
| Heavy cast-iron router with ball screws | 5080, 5080, 5080 | 1524, 1524, 381 | 0.01 | the Tormach 24R, whose figures these are (as above); its ball screws and cast-iron base from its maker's 24R page, its 900 lb from its specifications |

A kind for a rack-and-pinion gantry router was sought: its makers publish
that their larger routers are driven so, but not the speeds and
accelerations they are set up with, so there is none. The kinds stay starts,
never defaults: nothing is given figures without a person choosing a kind.

### Amended 2026-12-10: the Motion tab in rows, the kinds in a menu

The owner found the Motion tab a wall of text beside the Spindle tab: four
boxes of kinds, each with its examples, a table, its source and a button,
then seven fields with two lines of prose under them. So the tab is laid out
as the Spindle tab is:

- **The same rows always**: each axis's top speed and acceleration, the
  junction deviation and the fastest feed. Not said, each row reads *not
  said* and is no field: the seven figures stay all given or none, as the
  job keeps them, and a figure typed into one row alone could not be kept
  without inventing the other six.
- **One Start from… button**, as the Spindle tab's, opening a menu of the
  kinds, lightest built first, each line its name and its top speed and
  acceleration across and in Z in the app's units, in columns to compare at
  a glance; its examples and the source of its figures on hover. It stays
  once the figures are given, to start again from another kind.
- **One way back to not said**: the × ending the first row, as a value that
  may be left out ends its row, and the fields' menus.
- **One short hint** under the rows: where the figures come from (the
  controller's axis settings), what not said means, and while the figures
  are still a kind's, that they are that kind's, a start and not this
  machine's. The rest is in the rows' help: Top speed and Acceleration say
  to copy the controller's settings and that a timed run fits them better;
  each kind's examples and sources are in its line's hover.

The kinds, their figures, examples and sources, and what nothing chosen
means are as above.

## Result

**Tests with answers worked out by hand** (`path/motion/tests.rs`): a long
move from rest to rest and one too short to reach its feed, moves in line in
two pieces, a hundred and two thousand, a move that goes nowhere, a square
corner at the junction rule and straight back from a stop, a half circle at
its v²/r limit and a helix, a move mostly in Z at Z's lower speed and
acceleration, rapids, a feed over the top speed, and a rapid slowing to the
plunge in line after it.

**Against the owner's simulator.** Every program posted from the six jobs
kept in the repository (the two examples, `ops-3d`, `passes`, `dish` and `slotted`,
the motion given in memory, the files unchanged) and a dense finish, the
dish's 3D spiral at a 0.25 mm stepover, 33 programs from 3 s to 4.4 h, on
the router's fitted figures. The simulator reads the posted program; camcraft
plans the path it was posted from.

| Program | camcraft | simulator, its tool change off | apart |
|---|---:|---:|---:|
| rail-jig rough (pocket clearing) | 15 955.9 s | 15 772.9 s | +1.16% |
| rail-jig finish (parallel) | 1 685.6 s | 1 686.6 s | −0.06% |
| ops-3d rough, scallop, parallel, contour | 194.0, 346.7, 399.9, 263.6 s | 194.8, 347.5, 400.8, 264.3 s | −0.41% to −0.22% |
| dish rough, 3D spiral | 147.0, 144.2 s | 147.7, 144.6 s | −0.47%, −0.28% |
| dense 3D spiral | 446.4 s | 446.9 s | −0.11% |
| slotted rough (adaptive, slot clearing) | 267.5 s | 268.0 s | −0.19% |
| sheet, five programs | 15.9 to 623.6 s | 17.2 to 624.8 s | −7.6% to −0.17% |
| passes, seventeen programs | 3.2 to 770.5 s | 4.0 to 771.3 s | −20% to +0.28% |

Two things the two see differently account for every gap:

- **Where a program starts.** The simulator adds 20 s for each tool change,
  taken off above, and times the first moves of each program, across and
  down from where it takes the machine to be after the change, to where the
  path starts. camcraft times neither. That is a gap of 0.2 to 1.9 s the
  same at every tenth of the program, and all of the gap but on the
  rail-jig's roughing: on a program of a few seconds it is most of it, and
  on one of a minute or more under 2%.
- **Moves a micron long.** The rail-jig's pocket clearing leaves 10 913
  moves shorter than a micron, `passes`' 210, and its radial finish 127
  shorter than a hundredth of one. The pocket clearing's are steps of about
  0.9 µm sideways in its offset rings, which follow the part's outline
  jag for jag: a post writes to a micron, so about half of them round to
  nothing and are left out, and the rest are written as steps of a micron,
  in a direction the rounding chose. The planner takes each as the sharp
  corner it is on the path; on the program, half are gone and the rest turn
  another way. The planner run on the program as read back comes to
  15 771.1 s, within 2 s of the simulator. They are the strategy's to stop
  making; see *What is not done*.

Past the start, the gap at every tenth of each program stays within 0.6 s
of its gap at the end, but on the two pocket clearings, where the micron
moves build it up (to 162 s, 1.2%, on the rail-jig's, and 1.6 s on
`passes`'), and on two programs of under 7 s, where a move's end and the
line that writes it fall either side of a tenth.

None of the kept jobs is noted CC236 on this router: their feeds, 1500 to
2400 mm/min, are low for its acceleration, and they take from 0.1% to 8%
longer than at the feeds asked.

## What is not done

- **The micron-long moves are still made.** Taking them out of the offset
  rings where pocket clearing makes them moves every program cut from such a
  ring, since the post writes about half of them as micron steps, and
  smoothing a ring by even a micron can bring it that much nearer the part
  where it bends away from it; the offsets are one-sided by the arc
  tolerance, which a smoothing would have to stay inside. That is a change
  to pocket clearing to decide and test as such, not part of timing.
- **No jerk.** The planner's acceleration is constant; a controller that
  limits jerk is fitted as one that accelerates more slowly.
- **No look-ahead depth, no block rate.** A controller plans a few dozen
  moves ahead and reads blocks at its own rate; on a dense path of tiny moves
  either can hold it below what this planner says. Neither is modelled.
- **How a controller cuts an arc into chords** is not modelled, nor arcs a
  post writes as straight moves (shorter than 0.25 mm across).
- **No travel limits**, no check that a program stays inside the machine.
- **No fitting from a timed run.** The figures are the user's; camcraft does
  not yet fit them from a run's log.
- **No chip thickness yet.** The reached speed is what it needs; working it
  out is the next stage.
- **Tool changes are not timed**, nor dwells or a spindle's spin-up.
