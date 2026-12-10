# 0057. The Analyze tab

Date: 2026-11-26

*Overturned in part 2026-12-10* by
[decision 0093](0093-what-is-shown.md): Analyze is to be no mode of a
setup and no tab in the panel, but the lower part of the simulation's dock
under the view (its stage 3). Built: while a model or a layout is shown,
the panel is the selected thing's, not the hidden setup's analysis, and a
*show me* selects the operation its move is in, which reads that operation
alone, as the tree selecting it does (its stage 1); the tab is gone, and
the analysis is in the dock under the view, opened, its graphs directly
under the timeline on one time axis and the rest in a column beside them
(its stages 2 and 3, 2026-12-10). What it measures is as this record says.

## Context

Decision 0056 made every run in the app read what each tool meets and keep
it with each move: the readout says it of the move under the playhead, and
the path can be coloured by it. Neither says what a whole operation, or a
setup, comes to, nor how it changes over the time the program takes: where
the machine slows, how long the tool rubs, where it slots deep, how much of
its time it spends in air. The owner asked for a tab beside Playback, named
*Analyze*, for whatever is selected, reading top to bottom: figures, graphs
on one time axis with the playhead through them, the time cutting by chip
thickness, and what the checks found, each with a way to go there.

## Decision

**The tab is the transport bar's third, beside Setup and Playback.** The
view behaves as it does under Playback: the material cut as far as the
playhead, the cutter there, the transport and its keys, the readout and the
marks on the path. The panel on the right, where the properties are, holds
the tab instead while it is chosen. It is a mode of the setup
(`ViewMode::Analyze`) that plays back, so everything that asks whether a
setup is playing back answers yes, and a finding gone to from the tab stays
on the tab.

**What it reads.** An operation selected in the tree is read alone;
anything else, the setup, all of it. A row of buttons, an operation each,
reads others too, or leaves one out, never all; *all* reads the setup again.
The tree is followed only when its selection changes, so a press of the
buttons overrides the tree until its selection changes (`analyze::Picked`).
A line under the buttons says plainly what is read and what chose it: the
tree, or the buttons, naming what the tree has selected when they differ.

**Figures**, top first, each a label and its lines, never blank: the time,
on the machine and at the feeds asked where a machine says how it moves,
else at the feeds asked, estimated; how far the tool goes at a feed; how long
in material and how long in air; the chips' shares of the time cutting,
thin, in the window and thick, each operation against its own bit's window,
and the largest; the deepest cut and how far it cuts full width; how it goes
down into the material, down a helix, a ramp or straight down, and how many
times it lifts; and what the simulation took. Several operations add up. An
operation with no chips says why in the chips row, by name: its tool does
not say its flutes, it has no spindle speed, or the run did not read it;
and the shares say on their own line which operations they are of.
The time in material is the chips' own, sample by sample, where they are
known, as the run's report has it; where they are not, it is each move's
time by the share of its samples that met material, so it is still read.

**Graphs, on one time axis**, one under the other: the chip per tooth,
with the window shaded and labelled; the speed reached, solid, and the feed
asked, dashed; the depth of cut, with half the bit dashed and labelled, the
line CC239 holds a full-width cut to; the width of cut, as a share of the
bit; the removal a minute; and the height of the tip. These are the measures
the readout gives a move, over time, and the height, which says where in the
program the tool is (a level, a ramp, a lift) where the others do not.
Several operations run end to end, in machine order, a line and a name where
each starts; one not read between them is left out of the axis. Each is
drawn against its own bit: the window and the half bit are drawn per
operation.

Each graph keeps, per pixel column, the least and the most of what every
move that runs in that column reads, so one move's peak shows at any width
(`analyze::series::Columns`), and the mean over the time each holds in the
column. The range is drawn faint and the mean as a line at full strength: a
range alone was a solid block wherever a column held both a corner and a
straight run, as nearly every one does on a speed or width graph, and said
nothing of the level. A column no move of the
measure's kind runs in is a gap, not a zero: the cutting measures in air,
the speed on a rapid, which would dwarf the feeds. The columns are worked
out once for a run, the operations read and the panel's width, and kept
(`analyze::Analysis`); a frame only paints them. Bars take the stage-1
classes' colours where the measure has them (the chip's thin, in and thick,
the depth's quarter, half and one bit, the speed's at, slowed and under
half), and the rest the text's; nothing is told by colour alone: the window
is shaded and named, half the bit is a named dashed line, the feed asked is
dashed in the strongest text a pixel above the speed reached, so it shows
where the two are the same, and the playhead is the accent's line through
every graph, edged each side in the page's colour, with a notch at its top,
so it stands out on the bars of either palette. Where an operation has no
chips, its stretch of the chip graph says why in it. Clicked or dragged, a graph moves the playhead to the time under the
pointer, and the view follows as it does from the transport; hovered, it
says the time, the operation, and the least to the most there.

**Time by chip** is a bar chart, not over time: the share of the time
cutting with the chip in each thickness, the windows shaded and named. The
chips keep their time by thousandth of a millimetre as they are read, sample
by sample (`load::Chips::by_thickness`), so several operations, with
different bits, add up on one scale; the chart gathers them into bars as
wide as the panel allows.

**Flags** are the checks' findings for the operations read, and for the
setup's own when all are read, as the checks window gives them, each at a
move with *show me*, which takes the playhead there as a mark clicked on the
path does.

**The removal a minute.** The simulator lowers whole cells, each by the
first move to reach it, so what a move takes is known to within the cells
round its ends. On the example's roughing, moves a tenth of a micron long
each took 0.084 mm³ in ten microseconds: 600 cm³/min,
where a full-width pass 3 mm deep at 2000 mm/min takes 36. The volume is
right, and the total agrees with the run's; it is the cell's quantum over a
moment. So the rate is taken over stretches of consecutive moves in
material lasting a quarter of a second at least (`view::scene::RATE_OVER`),
air left out of both their volume and their time, what is left at an
operation's end joining its last stretch; each move in a stretch reads its
rate, in the graph and in the readout alike. The first version closed a
stretch wherever the tool left the material, however short, and took
single moves' rates in the readout; the 200 cm³/min it showed is read as
such a short stretch's, and none is left now. Over stretches so, the example's fastest is
36.1 cm³/min, its slot's own, and a test holds every stretch on the example
to what its moves could take, the bit's width by how deep each cut, along
it, and its footprint down as far as it falls. The quarter second is still
needed: a move's own rate is a cell over a moment.

The speed's colours are classed by the fastest in the column, not the
slowest: nearly every column holds a corner, so by the slowest every column
read as slowed right down.

## Not done here

Two cuts side by side; the measures of how sensibly a path goes (empty
entries, air, hops, direction). The figures leave room for a second column,
and the flags for more rows. Nothing of the tab fails a job, and no program
changes.

## Consequences

The readout's width reads *49% of the bit wide*. The panel fits the app's least width, scrolling down, never sideways. There
the view between the panels is narrower than the playback block, which
would lie over the tree, so the block is not drawn in a view too narrow for
it. (Since 2026-11-27 the block is gone from the view: its figures are on
the panel's Info tab and at the top of this one, decision 0056.) The
tab adds a figure per thousandth of a millimetre of chip to each operation's
chips, a few hundred numbers. Reading costs nothing more: the tab reads what
the run already kept.
