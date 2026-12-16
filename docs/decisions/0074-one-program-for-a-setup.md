# 0074 — One program for a setup

**Status:** decided, 2026-11-30: the owner asked for one file holding all of
a setup's operations. No program a job already posts moves. · **Milestone:**
0.15.0

> **Amended by [decision 0075](0075-nc-programs.md).** Whether a setup is
> written as one program or one for each operation is its NC program's
> `files`, not the setup's `programs`, and the program is named after the
> file name the NC program gives the setup, by default the setup's name. A
> format-1 file's `programs` is carried into the NC program its setup becomes
> part of, so every program it posted is posted again under the same name.

> **Amended by [decision 0111](0111-one-file-a-tool-where-a-tool-cannot-be-zeroed.md).**
> Only a profile that changes tools by `M6` writes a change of tool inside a
> program. One that stops for the operator (GRBL) cannot have the new tool
> zeroed while stopped, so a setup of more than one tool is refused as one
> program for it, as for a control with no tool change; the stop is written
> only at a program's start. What is said below of GRBL's stop between two
> tools no longer happens.

## Question

camcraft wrote one program per operation. A setup of a roughing and a
finish, two tools, was two files to load and start one after the other. The
owner wanted one file for the setup, with the tool changes inside it. What is
written between two operations, and how is the one program held to what each
operation's own program does?

## What is decided

A setup says how its programs are written, `programs`: `"per-operation"`, one
per operation as before, named `<setup>-NN-<operation>`, or `"per-setup"`, one
for the whole setup, named for the setup. A setup that does not say gets one
per operation, so every job already written posts what it posted. A setup
made new in the app says `"per-setup"`, and the file it is saved to says so.

The one program is each operation's own program, in order, but for what
begins and ends a program, written once (the header, the units, the safe
retract and the home, the footer), and what comes between two operations.
Block numbers run on through it. Between two operations, after the last
one's moves:

- the coolant off, if the last one had it on;
- the next one's comment, as it begins its own program;
- for another tool, what begins its own program: the spindle stopped, the
  tool straight up clear of everything (the profile's `safe_retract`), the
  tool change (the profile's `tool_change`: `T<n> M6`, or a stop for the
  operator to fit it), the work offset and the spindle started;
- for the same tool, the tool straight up clear of everything, the spindle
  left turning; the spindle word only where the speed differs, and where it
  turns the other way, the spindle stopped first and started again; the work
  offset only where it differs;
- the coolant on, if the next one has it;
- then across at the top and down to the next one's start, as an operation's
  first moves go after a tool change, never diagonally.

For Masso, between two tools, from `fixtures/jobs/dish.camcraft` posted as
one program (the roughing's last moves, then the spiral's first):

```text
N21470 Z4.5
N21475 G0 Z18.
(spiral - 3d-spiral - T2 G54)
N21480 M5
N21485 G28 G91 Z0
N21490 G90
(4mm ball)
N21495 T2 M6
N21500 G54
N21505 S18000 M3
N21510 G0 X3.722 Y0.725
N21515 Z18.
```

and between two operations of the same tool at the same speed, from the
pocket setup of `fixtures/jobs/passes.camcraft`:

```text
N41010 Z16.
N41015 G0 Z26.
(scallop-trimmed - scallop - T3 G54)
N41020 G28 G91 Z0
N41025 G90
N41030 G0 X-8.574 Y-7.989
N41035 Z26.
```

Everything is the profile's own (`safe_retract`, `tool_change`,
`length_offset`); nothing is one controller's, so every built-in profile
writes it. A profile with no safe retract cannot post a setup as one
program: nothing says how to take the tool clear, and it is refused, saying
so.

## Why the tool always goes up clear between two operations

Each operation's moves are checked against the material as it stands when it
cuts, inside that operation: its links, its heights, its crossing height.
Nothing has checked a move from the end of one operation to the start of the
next. The finish's crossing height is clear of what the finish cuts over, not
of what the roughing left standing between where the roughing stopped and
where the finish starts. So between two operations the tool goes straight up
from where the one ended, to the top of its travel, and across there, as it
does before every tool change and at the start of every program today. The
cost is a few seconds of travel per operation; the alternative is a move
nothing checked.

The spindle keeps turning while the same tool goes up and across: stopping it
and starting it again costs the spin-up and gains nothing, since the tool is
lifted clear before it moves across, and comes down at rapid only to the
next operation's start, above the material, as after every tool change. For
another tool it is stopped first, as before every tool change today and in
the owner's program.

## How it is held

The one program is read back as a controller would and checked as each
per-operation program is, each operation against its own path: its tool, work
offset, spindle and coolant in force before it cuts, every move reached in
order at its feed. Between two operations the reader holds the tool to the
rule above: it may not move at all until it is at the top of its travel, and
may go across only there. After a stop for the operator to fit a tool, it
comes to the next start from wherever they left it, as a program comes to
its first. Turning the spindle the other way without stopping it is refused
in any program.

A test posts every setup of every held job and example as one program, and
each operation alone, and reads both back: each operation's motion in the one
program is its own program's, move for move, and what is written between two
operations is exactly the frame above, line for line. The same is held for
every built-in profile on the example job with two tools, one tool, and one
tool at two speeds, and for every profile, set every way, in both units, over
six operations of three tools, the same tool at another speed, with coolant
and turning the other way. Faults put in on purpose (no retract between two
operations, a tool change left out, a speed not set) are each caught.

Only one thing differs, by design: after the same tool, with a profile that
stops for the operator to change tools (GRBL), the one program comes across
at the top and then down, where the operation's own program, starting after
the operator has had the machine, comes down to its crossing height first.

## Not done

The one program's hash is not held: it is held to the per-operation programs,
whose hashes are.
