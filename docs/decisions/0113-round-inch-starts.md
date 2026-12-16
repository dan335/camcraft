# 0113 — Round inch values where a job is in inches

**Status:** built on branch `inch-defaults`, 2026-12-16, on the owner's word
of that day; the choice for a change of unit and three inch values await his
review (below). No program moves and no golden hash changes.

## Question

The owner: in a job in millimetres a new box starts at 300 by 150 by 25 mm;
in a job in inches it started at the same box in inches, 11.811 by 5.906 by
0.984. "In the 100 mm example it should default to 4 in", and "this is for
everything". How should a job in inches get round values without changing
what any saved job means?

## What was decided

**What the app makes starts at round inch values; the job format does not
change.** A job file still means the millimetre default for every setting it
leaves out, whatever its unit ([0047](0047-a-saved-job-keeps-its-meaning.md)
is untouched, and `job-defaults/version-5.txt` with it). Making the format's
defaults depend on the unit was set aside: it would have meant two tables of
defaults in the format for ever, a change to how every default is read, and
values that change when the unit changes.

In their place, what the app makes in a job in inches (a job, a model, a
stock or sheet, a clamp, an operation, its tabs and its levels when ticked,
a new tool in the library, and a machine's fastest feed in the machine
library, while the libraries show inches) is given round inch values, written into the job
as any value set. The precedent is a job of metal, which starts at a metal's
tolerance and shows that as its default (`Job::starting_tolerance`).

**One table.** `camcraft_core::job::starting` holds every value, each with
its millimetre and its inch value, and `table()` lists them. docs/jobs.md
shows the same table
([What new things start at in inches](../jobs.md#what-new-things-start-at-in-inches)),
and a test holds the two to agree. In a job in millimetres each start is the
millimetre value exactly, the value the code used before, so nothing there
changes.

**How an operation gets them.** `MadeFor` carries the job's unit, and
`Operation::fresh_for` calls `Operation::fit_unit` after fitting a metal and
before copying a preset in: each length and feed still at its millimetre
start becomes its inch value; anything a metal or a preset gave is left. The
panel's defaults are a fresh operation made the same way, so an operation as
it started shows nothing changed, and Reset goes back to the inch value.

**How the values were chosen.** The value a person working in inches would
type, near the millimetre one. What keeps the tool clear of the stock or a
clamp rounds up in real size, never down (a test holds it); what limits a
cut rounds to the nearer value. Ratios, counts, angles and values worked out
from the tool or the stock are the same in either unit.

**A change of unit changes no value in the job**, as before. A value that
started in the old unit, such as a 5 mm retract height in a job made inches,
then shows as changed from 0.2 in, which is true; Reset makes it 0.2 in. The
Unit row's help says so.

**A new stock round its models** starts 25 mm (1 in) larger along X and
Y on each side and 2 mm (0.08 in) over the top, on the owner's word of the
same day ("for around model stock default should be larger. like 1 inch"),
where it started 2 mm larger each way. It comes from the same table
(`StockSpec::starting`); `StockSpec::default`, which a job file never reads
in place of a stock it leaves out, keeps its 2 mm for the tests built on it.

## For the owner

- The change of unit: nothing moves, as above. The other way, values left at
  the old unit's start taking the new unit's, was set aside so that a change
  of unit never moves a cut.
- A metal job's tolerance in inches is 0.0004 in, the nearest to 0.01 mm;
  0.0005 in is the more usual figure but coarser by a quarter.
- A thread's pitch, and a new thread mill's, is 0.05 in, 20 threads an inch,
  the nearest common inch thread to 1 mm's 25.4.
- The sheet's spacing and border and the gaps beside a copy are 0.5 in, room
  for a quarter-inch tool, where 0.4 in would be nearer 10 mm.
