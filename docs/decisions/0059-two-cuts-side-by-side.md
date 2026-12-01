# 0059. Two cuts side by side

Date: 2026-11-26

## Context

The Analyze tab (decision 0057) reads one cut: an operation, several added
up, or a setup. The plan for it asked for two side by side: "with two
operations selected, or the same operation before and after a change of
settings, the figures sit in two columns with the difference between, and
the graphs overlay." The change of settings is the case that matters most:
did the stepover, the feed or the entry do what it was meant to? That needs
the reading from before the change held while the job is changed and made
again.

## Decision

**A kept reading.** *Keep to compare* on the tab holds what it reads now
(`analyze::Kept`): which operations, every figure, the sense figures, the
time by chip, and the graphs' columns, kept at 2 048 across its own time
(`series::FINE`) and gathered to whatever width they are drawn at
(`Columns::rebin`: each column's least and most the least and most of
those gathered into it, its mean theirs by the time each held, so a kept
reading drawn at a width is what was drawn at that width then). It is
called by its operations and setup, and how long ago it was kept: the app
keeps no clock of the day, and how long ago says as much. It belongs to the
open document, outlives runs made again and edits to the job, is never
saved in the job file, and goes when the document closes or *drop* is
pressed. One at a time.

**Kept against now.** While one is kept, the figures and the sense figures
sit in three columns: kept, now, and the difference, now less kept, with,
where the figure is a quantity (a time, a length, a volume, a count), that
as a share of the kept one. A share's difference is in points, with no
share of a share. Each graph draws both: now as before, its range faint
and its mean a line; the kept, its mean only, dotted, in a violet no class
of the stage-1 colours uses, deepened on a light palette, with a legend
over the graphs. Each cut runs on its own time from its own start, and the
axis is as long as the longer. The time by chip draws now's bars as before
and the kept's as outlines on the same bars. Hovered, a graph or a bar
reads both.

**Two operations side by side.** With two read and nothing kept, a switch
sets them added up, as before, or side by side: the first against the
second, drawn as kept against now, the first in the kept's place, both
named over the graphs. Two different operations do not correspond in time,
and on one axis of seconds a 28-minute finish was a sliver under a
five-hour roughing: so each runs over its own whole length, the axis a
share of each one's time, labelled so, and a hover gives each its own time
there. Kept against now stays on seconds, where one cut getting longer is
the point. The playhead belongs to the cut that can be played: now, or of
two operations, whichever it is in, along its own length.

**Rows that do not apply.** A figure is left out where its measure applies
to nothing read: a finish's depth where nothing finishes a surface, which
side the material is on and the passes against it where nothing is asked
to cut one way, entries and how far they are fed down where nothing goes
down into material by a ramp or helix, how it goes down where it never
does, lifts that could have stayed down where it never lifts, the entry
feeds where nothing is fed at them, how far it cuts full width where
nothing was read. Set against another, a row that applies to neither is
left out, and one that applies to one shows a dash on the other, not a
nought.

**No judging.** A difference is a number with its sign. No colour says
better or worse: a shorter time may be worse cutting, and a smaller chip
better or worse by the window.

Nothing here changes a program or a job file.

## Consequences

The kept columns are a few hundred kilobytes; the figures a few hundred
numbers. What the tab draws, the columns now and of what it is set
against, gathered to the width, and every figure's text, is worked out once
for a run, the operations read, the width, the reading kept and the units
(`panel::Prepared`), as the columns alone were before, not each frame.
