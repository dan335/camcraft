# 0056 — What the tool did, in the app

**Status:** decided, 2026-11-26; stage 1 done · **Milestone:** 0.13.2

*Overturned in part 2026-12-10* by
[decision 0093](0093-what-is-shown.md): the panel on the right is always
the selected thing's, and what the tool does at the playhead moves under the
view (its stage 2). Built: while a model or a layout is shown, the panel
is the selected thing's, never a hidden setup's *Info* (its stage 1); the
*Info* and *Properties* tabs are gone, the panel is always the selected
thing's, and *At the playhead* is in the dock under the view, opened (its
stage 2, 2026-12-10).

## Question

A run can say what chip each tooth takes, move by move, at the speed the
machine reaches there ([decision 0054](0054-the-chip-a-tooth-takes.md)), but
only the command line said it, and only as a line for each operation. The
owner asked for it where the program is watched: "we have info like chipload
during playback right? we should show that info", a short readout during
playback, and a tab beside Playback, *Analyze*, with figures and graphs for
the cut or cuts chosen. He decided the app reads it on every run, and that
nothing of it may fail a job. What does the app keep of each move, what does
it show under the playhead, how is the path coloured by it, and what does
reading it on every run cost?

This is the first of two stages: the reading on every run, what is kept of
each move, the readout and the colours. The *Analyze* tab is the second, and
reads what this one keeps.

## What was known

- **What a run reads** (decision 0054): for each move, what of the tool met
  material, at the simulator's own step, from which the chip each tooth takes
  is worked out at the speed the machine reaches
  ([decision 0053](0053-how-a-machine-moves.md)) or at the feed asked. Its
  cost: a run of the kept jobs a tenth to a half longer, most on 3D
  finishing, where every sample reads the profile over the whole footprint.
- **What the simulator knows of a move.** Each move lowers the cells under
  the tool's underside; the material's volume is the sum of the cells'
  heights. How far each cell a move lowers falls is known where it is
  lowered, so what a move takes is one more sum where the sweep already
  works, not a figure made up from a depth, a width and a feed.
- **Telling colours apart.** About one man in twelve does not tell red from
  green well; blue against yellow, and lightness, hold for nearly everyone
  (Okabe and Ito, *Color Universal Design*, 2008). A line one or two pixels
  wide shows its colour less than an area does, so a class worth looking at
  is better told twice: by its colour and by its width.
- **The app's palettes.** The view's background is the theme's; the app
  ships its own dark palette and 23 of Omarchy's, three of them light. What
  the view draws with a meaning keeps the design system's colours whatever
  the theme ([decision 0018](0018-themes.md)).

## Decision

**The app reads what each tool meets on every run** (`Control::read_chips`,
set where the app starts a run). The command line keeps `--chips` as it was.
Reading changes nothing a run makes, and nothing of it fails a job: a tool
that does not say its flutes, or an operation with no spindle speed, has no
chips, and says why where they would be shown.

**The simulator says what each move took.** As it lowers each cell it adds
how far the cell fell, to the `f32` the cell now holds, and tells the watcher
with how deep the move cut (`MoveCut::removed`, `sim::stock::Watcher`); the
rows of a sweep cut in parallel are added in their order, so the figure is
the same on any number of threads. The reading keeps it for every move that
took any, read or not (`Met::removed`). A sweep's moves together take what
the material's volume fell by, to rounding.

**Each move keeps what the tool did on it** (`Cut`, with the move in the
scene the app draws from), in `f32`, about 48 bytes beside the move's own:
whether it met material, in air, or was not read; the fastest the machine
goes along it (`Reached::fastest`), where the setup's machine says how it
moves; its largest chip and its seconds in material below, inside and above
the window, where its chips can be worked out; how deep the material it cuts stood
over the tip, the side's arc of engagement and how deep it stood where the
cut was full width; and what the simulator took. Each operation keeps its
chips in all (`OpChips`: the window, whether the speeds are the machine's,
the seconds and lengths in each state, its largest chip and where) or why it
has none. The chips are worked out from the same reading, plan and spindle
speed as the run's report, so an operation's moves together come to what
the report says. The time a move starts at, its kind and the feed asked are
the move's already, and the clock is the machine's where it says how it
moves, else at the feeds asked.

**Under the playhead**, the panel on the right, playing back, says of the
move under way, on its *Info* tab (amended 2026-11-27; first, a block at
the foot of the view, below):

| Row | What it says |
|---|---|
| operation | the operation the move is in |
| tool | its tool by its name in the job, and how wide it is, `rough-6-flat, 6 mm across` |
| move | its kind, as the path's own kinds are named, in its kind's colour, and which move it is of how many, `1,204 of 18,310` |
| speed | the fastest the machine gets to on it, of the feed asked, `2,690 of 5,842 mm/min`; only the feed asked where the machine does not say how it moves |
| chip | its largest chip against the window, `0.071 mm, under 0.150 to 0.200`, with three boxes, thin, in the window and thick, the one where most of its time in material falls filled; where the largest is not where most of the time is, `up to 0.170 mm, mostly under …` |
| cut | how deep, and how wide a share of the bit: `9.8 mm deep, 19% of the bit`, `full width`, or `its end only` where its side met nothing |
| removal | what the simulator took on it over how long it takes, in cm³ or in³ a minute |
| material | what the stock is made of, whose window the chip is held to; `hardwood, as the stock does not say` where it does not (decision 0061) |
| time | `12:40 of 28:06`, on the machine or at the feeds asked, and which |
| tool at | where the tool's tip is, `X12.40 Y-3.00 Z-6.20 mm` |
| found | how many things the checks found at the move, each then shown under the rows as the checks window shows it |

The width follows from the arc: a flat side cutting a share `w` of its
diameter is in material over an arc whose cosine is `1 − 2w`, so
`w = (1 − cos arc) / 2`, and a half circle is all of it; a cut is *full
width* where it was read so (decision 0054). In air the cutting rows are
a dash and the chip says *in air*; with no chips, the chip says why. Units
follow Settings. Every row is there on every move, so the rows keep their
places as it plays; what was found comes last, so a move with findings moves
nothing above them. All of it is what the scene keeps already: nothing is
worked out for the panel but the text.

**Why the panel, not the view (2026-11-27).** The figures were first a block
floating at the foot of the view, beside the transport. It lay over the path
and the material it spoke of, and at the app's least width it had no room
and was left out. The owner asked for it on the right instead, with the
selection's properties still a tab away. Playing back, the panel on the
right therefore has two tabs, *Info* and *Properties*: Info is shown each
time playback starts from Setup, since what the tool does is what playback
is for, and the tab chosen is then kept, through clicks in the tree too, so
choosing an operation to see where it is does not take the figures away.
Setting up, the panel has no tabs, as before. On the *Analyze* tab, which is
the panel, the same rows sit at its top, above what scrolls, under a header
that folds and stays folded; one function draws them in both places. The
marks on the path, the legend and the line on moving the view stay on the
view.

**The path coloured by a measure**, picked in the Show panel, with a legend
of what each colour means and how many moves fall in it:

| Measure | Classes |
|---|---|
| kind of move | by role, as before, and the default |
| chip | thin, under the window (blue, wide); in the window (green); thick, over it (amber, wide) |
| speed reached | at the feed asked, from 95% of it (green); slowed, from half (amber); under half (blue, wide) |
| depth of cut | to a quarter of the bit's diameter (blue); to half (green); to one (amber); deeper (red, wide) |

A move in air is faint whatever the measure, and one whose measure is not
known (no chips, not read, no machine) is drawn in the quiet text's colour,
the legend saying why. The colours are the design system's path blue,
green and amber and its error red; no measure puts the green next to the red,
so a red-green eye tells each class from its neighbours, and the classes to
look at first are twice as wide. On a light palette they are deepened by a
third towards black, so they stand off its background as they do off a dark
one. Each move carries its class under each measure, four bits each, so
changing the measure uploads nothing.

**What the checks found at a move is marked on the path**, while it is
played back: a diamond where the move ends, red for a failure, amber for a
warning and the text's colour for a note, as CC238 and CC239 are. Hovered,
it says what was found; clicked, the playhead goes there, as the checks
window's *go there* does.

**Reading within the sweep's own loop is not done here.** Decision 0054
names it as the way to read on every run cheaply. The sweep visits the cells
under the tool, the reading the tool's elements: what it would take is a
sweep that, at each of its own samples along a sloping move, also gives each
profile cell it visits the element's `f · n` and depth, and a level move,
swept exactly as a capsule with no samples, sampled at the reading's step;
and the side, which the reading reads just outside the rim, where the sweep
never goes, read on its own still. It would change the sweep every program
passes through, and gain less than the profile's share of the reading. The
cost of reading as it is was measured on the app's own runs instead (see
*Result*).

## Result

**What reading on every run costs the app.** Each kept job's every setup
generated as the app's worker generates it, on the threads it gives a run,
the toolpaths laid out for drawing as each operation is made and at the
end (`worker::tests::generate_times`, release, on this PC's performance
cores), the fastest of three runs each way; first as the reading was, then
with each cell ahead asked whether the tool cuts it (below):

| Job | Not read | Read | More | Read, cells asked | More |
|---|---:|---:|---:|---:|---:|
| rail-jig | 11.64 s | 14.83 s | +27% | 17.78 s | +53% |
| sheet | 0.42 s | 0.61 s | +47% | 0.73 s | +74% |
| dish | 3.47 s | 4.40 s | +27% | 4.50 s | +28% |
| ops-3d | 4.71 s | 7.72 s | +64% | 8.22 s | +56% |
| passes | 12.52 s | 20.15 s | +61% | 20.92 s | +67% |
| slotted | 1.38 s | 1.59 s | +15% | 1.96 s | +43% |

(Each pair of columns from its own runs; the times not read, the same code,
moved by up to 0.5 s between them.) A quarter to three quarters more: as
decision 0054 measured on the command line (+15% to +54%), and more here,
as the app also works out each operation's chips for drawing, again for
every operation made so far each time one is made, and each cell ahead of
the side is followed on along the path. On the kept jobs that asks about
24 to 28 cells a sample (154 million on the example's roughing, 6.4 million
samples), and where the moves are short each walks on through several of
the moves after: 19 pieces of path a cell on the sheet, through its helixes
and arcs. A first version that walked every cell took +66% to +116%; a
cell ahead of a straight level move longer than any the side reads is now
taken as cut without asking, and a walk stops once it has gone round the
circle within which the tool can reach the cell. The owner chose to read on
every run knowing it costs this; reading within the sweep (above), or
tracking the cells ahead through the sweep itself, are the ways to cut it.

**Walls the tool does not cut.** Stage 1 as first built gave CC239 on the
example job 5 964 full-width cuts, 132 692 mm of them, deepest 42.41 mm, on
a roughing 3 mm a level, and coloured the lower levels round its outside
*over one bit deep*. Traced at the samples that read it, the side's
elements squarely ahead (cosine 0.73 to 1.0 from the way the tool goes) read
32.21 mm in the move's last samples, the rest of the front 3 mm: the move
cuts its 3 mm and stops short of a wall 32 mm taller, which the side reads
half a cell's diagonal past the rim and the tool never reaches. Made-up
material showed the same at the flanks: along the bottom of a channel its
own width between walls 40 mm above its tip, a flat tool taking 3 mm read
40 mm. One cause: whether a cell read outside the rim is material the tool
cuts depends on where the tool goes next, and the reading did not ask. Now
it does (decision 0054, *A cell the side reads counts only where the tool
goes on to cut it*), with the simulator's own test of a cell, and the three
samples traced again read 3 mm: 33 of the last one's cells ahead, the wall,
judged not cut, and the sweep lowered none of them for the rest of the
roughing. Before and after, the jobs kept in the repository, their tools
given two flutes (the example's roughing bit one, on a machine), CC239:

| Job, operation | Before: cuts, length, deepest | After |
|---|---|---|
| rail-jig, rough | 5 964, 132 692 mm, 42.41 mm | 3 796, 32 221 mm, 3.00 mm |
| sheet, plate pocket | 6, 54 mm, 8.00 mm | none |
| sheet, plate holes | 411, 2 774 mm, 20.00 mm | 15, 70 mm, 10.00 mm |
| sheet, block pockets | 6, 18 mm, 8.00 mm | none |
| sheet, cut out | 486, 11 203 mm, 20.00 mm | 315, 9 305 mm, 5.00 mm |
| dish, rough | 8, 142 mm, 5.50 mm | the same |
| ops-3d, rough | 11, 141 mm, 5.00 mm | the same |
| passes, profile-tabs | 37, 573 mm, 8.00 mm | 7, 104 mm, 8.00 mm |
| passes, clear | 1, 8 mm, 6.00 mm | none |
| slotted, rough | 771, 877 mm, 5.00 mm | 3, 22 mm, 5.00 mm |

The chips lines barely move: their shares come from the chips the side and
the end take, and the cells that no longer count were few of a sample's.
On the example (its roughing bit one flute) the roughing's time in
material goes from 24% below, 73% inside and 3% above the window to 24%,
76% and 0%, its largest chip 0.125 mm either way; the rail-jig, sheet,
dish, ops-3d, passes and slotted lines are as they were (every share 100%
below), but ops-3d's contour's largest chip, 0.042 mm to 0.028 mm, and
passes' contour-climb's, 0.017 mm to 0.015 mm, each taken before by an
element ahead whose cell the tool does not cut. The example's 3% above the
window came through the chart's cut past a diameter deep: read 32 mm deep,
a move's most was cut by half, to 0.087 mm, under its 0.125 mm chip; read
3 mm deep, none is. The example's depth of cut, by class (in air, to a
quarter of the bit, to half, to one, deeper):

| | In air | ≤ ¼ | ¼ to ½ | ½ to 1 | > 1 |
|---|---:|---:|---:|---:|---:|
| Before | 37 864 | 19 635 | 112 620 | 150 122 | 16 735 |
| After | 37 920 | 20 422 | 116 878 | 161 186 | 570 |

What is left over one bit deep is the finish's, none of the roughing's:
its 6 mm ball plunging straight down beside the walls the roughing left
0.5 mm of stock on, the footprint's cells it lowers standing 6.0 to 6.2 mm
above its tip. That material is in the tool's way, the sweep cuts it, and
it is no reading of a wall it does not cut. The roughing's 3 796 cuts
CC239 still named, and most of its moves in *half the bit to one bit*, were
3 mm cuts on a 6 mm bit read a few millionths of a millimetre over 3 mm:
the material is kept in `f32`, and half the bit is the line.

**A depth is past a line only by more than the reading can tell**
(2026-11-26): `load::deeper_than` holds a depth against a limit with
`IN_MATERIAL`, a micron, to spare, and CC239's half a diameter and the
depth classes both ask it; no second constant. The same for a chip against
its window: it is out of it only by more than half a 255th of its chip load,
what the lead `f · n` is kept to (`load::chip_known`), and the block prints a
chip to as many places as tell it from the window's ends, so a chip of
0.1240 mm reads "under 0.1245 to 0.1745", not "0.124 mm, under 0.124".
After, on the example: CC239 names nothing (it named 3 796 cuts, 32 221 mm);
the sheet's, the dish's, ops-3d's, passes' and slotted's are as in the table
above. Its depth classes:

| | In air | ≤ ¼ | ¼ to ½ | ½ to 1 | > 1 |
|---|---:|---:|---:|---:|---:|
| Before | 37 920 | 20 422 | 116 878 | 161 186 | 570 |
| After | 37 920 | 20 446 | 275 515 | 2 525 | 570 |

The roughing has none past half the bit now; the 2 525 are the finish's
ball plunging beside the walls. The chips lines do not move: the roughing's
time in material is still 24% below, 76% inside and 0% above, its largest
0.125 mm. Its 24% below are where the machine slows, at corners and the ends
of passes, each under the window by more than its chip is known to. At the
roughing's full feed a chip is 0.125 mm times the lead, kept in 255ths: a
lead of 254/255 is a chip of 0.1245 mm, in the window, and one of 253/255
is 0.1240 mm, under its 0.12449 mm by twice the 0.00025 mm it is known to.

**Whether the tool goes on to cut a cell** is asked of the simulator
(`Stock::lowers`), which says of a cell what the sweep does to it, the
tool's underside at its distance from each piece the sweep cuts, as the
cell holds it in `f32`; a test holds it to sweeping the move, cell for cell,
level, sloping, down and round an arc. Along a level piece no higher than
the sample's tip the answer is the cell's distance from the piece against
the radius alone, and the reading works it out so there; ahead of a
straight level move longer than any cell the side reads, every cell ahead is
cut. What follows the moves known so far is not known while a run links its
path, so a move whose samples wait on it is kept back, in order, until the
next moves come; read whole or a move at a time, the made-up material reads
the same. `least_square` stays: a wall the tool runs beside is never cut,
but it is in the arc, as the side at its flank is in material, and it is
what tells a tool running along a wall it has cut from one taking a strip
(`a_wall_already_cut_is_not_material`). So does dropping what was read of a
move that cut nothing: a link down beside a wall reads the wall, and the
pass after it cuts that wall, so following the path on would count it
(`a_move_that_cuts_nothing_met_nothing`).

**Against the roughing's own arc**, read along a pass with cells asked as
at a sample with none asked: 30.79° against 29.07° at a 0.6 mm width,
42.63° against 41.58° at 1.2, 52.11° against 51.20° at 1.778, 62.76°
against 61.64° at 2.5 and 80.53° against 80.79° at 4 (0.1 mm cells), the
same as before. On the slotted boss the middle of 9 424 level cuts' arcs is
51.3° against the 53.1° the roughing steers by (54.5° before), its helixes
still bore down full width deeper than half the tool, 201 mm of them, and
with slot clearing its slots run full width along the levels, 392 mm
against 72 mm without, each leg as deep as it goes down.

**What it changes**: no program. The material is cut as before; what a move
took is a sum beside the cut, and the golden tests, which read the chips on
one thread and on eight, post every kept job as recorded on Windows and
Linux and hold what each tool met, now with what each move took, the same
on both.

**Against the run's report.** On the hinge fixture's roughing and finish,
the tools given two flutes and a machine, each operation's moves together
come to the shares of time and length in each state that its chips line
gives, and its largest chip is on the move the line names; what the moves
took adds up to what the run removed, to a ten-thousandth
(`view::scene::tests`). What a sweep's moves take adds up to what the
material's volume fell by, move by move and in all, level, sloping, down
and round an arc (`sim::stock::tests`).

**Colours.** Simulated as a deuteranope, protanope and tritanope see them
(Machado, Oliveira and Fernandes, 2009), the classes of the chip and of the
speed are at least 27 ΔE apart for a red-green eye on the dark palette and
20 on a light one; the depth's green and red, two classes apart with amber
between and the red drawn wide, 14 and 10. A blue-yellow eye, far rarer,
tells the path's blue from its green least, 12 and 9. Against the background each
class but in air stands at a contrast of 6.5 to 12 on the dark palette and
3.8 to 6.3 deepened on a white one.

## What is not done

- **The *Analyze* tab**, figures and graphs for the cut or cuts chosen: the
  second stage, from what each move keeps here.
- **The speed at the playhead.** The panel gives the fastest the machine
  gets to on the move, not its speed at the playhead's place along it.
- **The colours of the moves by role on a light palette** stay as they were:
  only the measures' are deepened.
- **Reading within the sweep's own loop** (above).
