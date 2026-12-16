# 0111 — One file a tool where a tool cannot be zeroed inside a program

**Status:** accepted, 2026-12-16, from the coordinator's brief for branch
`grbl-one-tool-a-file`. A safety fix found by a bug hunt of release 0.24.0.
No held program moves: no held job posts with GRBL. Amends
[0074](0074-one-program-for-a-setup.md) (what is written between two tools)
for a profile that stops for the operator, and what
[0075](0075-nc-programs.md) gives an NC program made in the app.

## Question

An NC program on a machine posting `grbl`, writing one file for each setup
(`files = "per-setup"`, what an NC program made in the app writes), wrote a
setup of two tools as one program with the change inside it:

```text
M5
G53 G0 Z0
(fit tool 2: 3mm flat)
T2
M0
G54
S20000 M3
G0 Z23
```

The control has no tool table, and nothing in the program sets the new
tool's zero. The profile and the post assumed the operator would jog and
touch off the new tool during the stop. Can they, and if not, what should a
program for such a control be?

## What the control does

From GRBL 1.1's own documentation (its wiki pages *Grbl v1.1 Jogging*,
*Grbl v1.1 Commands* and *Grbl v1.1 Interface*; its source was not read):

- a jog is taken only while the control is idle or already jogging;
- cycle start resumes the stop at `M0` as it resumes a feed hold: the stop
  is a pause of the running program, not the idle state;
- a `$` command is taken only while the control is idle;
- the documentation says nothing of setting a work zero during the pause. A
  line typed into the sender while a program streams goes in behind the
  lines of the program already sent.

So at `M0` the operator can change the tool but cannot jog down to the
stock to touch it off, and nothing documented lets a new zero be set. The
second tool then cuts at the first tool's zero, wrong by the difference in
how far the two stick out of the collet: deeper than asked, into the part or
the bed, or in the air. Nothing warned. Where the documentation does not
settle it, the safer reading is taken.

## What is decided

**A program can change tools inside it only by `M6`**
(`Profile::changes_tools_in_program`), where the control takes up the new
tool's length itself: by a changer and a tool table, or by its own tool
change that measures the tool. A profile that stops for the operator
(`tool_change = "pause"`, GRBL's) or has no tool change at all
(`"none"`, CutControl's) cannot: a setup of more than one tool posted as one
program is refused before anything is written, as it was for `"none"`, saying
to write one file for each tool or one for each operation. The stop for the
operator stays at the start of each program, where the comment says which
tool to fit; the operator zeroes it before pressing cycle start, as the
program's work-zero lines say.

**An NC program made in the app on such a machine writes one file for each
tool.** Its files follow its machine (`Document::files_for`): one for each
tool where the machine's post cannot change tools inside a program, one for
each setup otherwise, or where that is not known yet (a profile file not
read). Put on another machine, an NC program's files follow the new
machine's while they are still the last machine's; a choice of the user's is
kept. What the panel shows as changed is measured from the same default.
A job made new in the app starts on *My machine* posting `masso`, so it
still writes one file for each setup until a GRBL or CutControl machine is
chosen.

On the command line nothing changes: an NC program that does not say writes
one file for each operation, one tool each, and one that says `"per-setup"`
for a GRBL machine is refused with the message above.

## Why GRBL keeps its stop and its profile is not changed

Only the built-in GRBL profile uses `"pause"`. Making it `"none"` would
have moved every GRBL program (no `T` and no `M0` at the start) for no gain
in safety once a program holds one tool. The stop is no hazard at a
program's start: the tool is fitted and zeroed before the program is
started, and the stop only holds until cycle start. What was wrong was the
change inside a program, and that is wrong for any control that stops for
the operator with nothing in the program to zero the tool, not for GRBL
alone, so the rule is the style's.

A profile file of a user's that says `"pause"` for a control on which the
operator can touch off during the stop loses the change inside a program;
it writes one file for each tool instead, which is safe on any control. A
control that measures its tools at a change is `"m6"`'s.

## Homing

GRBL's and CutControl's safe retract is `G53 G0 Z0`, the top of Z in machine
coordinates once the machine has homed. On a machine that does not home,
machine Z0 is wherever Z was when it was switched on, and the line can
drive the tool down into the work. The programs are not changed; the job
guide now says that these machines must be homed before a program is run,
and why. Whether to offer a profile for a machine that does not home is the
owner's to decide.

## What it costs, and what is left

- A GRBL user who posted one file for each setup with two tools is refused
  and must choose one file for each tool: a file a tool to load and start.
- A machine's post changed in the machine library does not change the files
  of the NC programs on it; the panel then says why one file for each setup
  cannot be posted, as before.
- Nothing has been run on a GRBL control by camcraft's authors; the reading
  of the documentation above is all there is.
