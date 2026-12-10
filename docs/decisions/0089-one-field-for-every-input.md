# 0089 — One field for every input, its range core's, in the job's unit

**Status:** decided, 2026-12-09: the owner approved the inputs plan and
settled the five points below. Built the same day, in stages, on the inputs
rework. No program a job already posts moves. Revises
[decision 0078](0078-variables-and-the-jobs-unit.md) on what changing the job's unit
does to its formulas. · **Milestone:** 0.21.0

## Question

A number was typed into one of several widgets, each with rules of its own.
Some took a value at every key, some only on Enter. Some clamped what they
were given; others did not. Each showed as many places as its step happened
to give. Each panel wrote its own range beside the field, apart from the
check core makes of the same setting. So a field could refuse a value the
checks take, or take one they then refuse. Choices were drawn four ways:
a list that drops, a row of buttons, radio buttons and a ticked box. And the
unit a job's fields showed was the app's, while the job had a unit of its
own that only its formulas read, which nobody could see.

What does a person typing a value meet, in every panel and window, and where
does what a field takes come from?

## What was decided with the owner

1. Dragging a number is kept, once the pointer has plainly moved, and can be
   turned off in Settings.
2. Enter takes what is typed and keeps the keyboard in the field, all of it
   selected.
3. Tab goes past the ƒ, ↺ and × buttons beside a field.
4. A length typed in another unit is converted to the field's.
5. The job's unit is the unit its fields show and read, and it is plain to
   see: chosen at the top of the job's panel and shown at the end of its tab.

## The design chosen

**One number field.** Every number is typed into `ui::field::Number`, which
goes one way: at rest; typed into; then what was typed taken, refused or put
back ([docs/app.md](../app.md#documents) says it in full). Nothing is taken
at a key, and what is typed is taken before anything reads the job
([decision 0088](0088-what-is-typed-is-taken-first.md)); nothing is
clamped, and a value already out of range is shown marked and left as it
is. Names, descriptions, file names and filters are the same kind of field
for text.

**A field says what it edits, and nothing about how it is shown.** A call
site gives the setting and its quantity: `m.entry(stepover, &entries::STEPOVER)`
for an operation, `m.field(size, Quantity::Length).within(limits::SIZE)` for
anything else. Its places, step and unit come from the quantity, in the
job's unit (`show::way`). A step of its own is left only where a comment
says why: a tolerance and a junction deviation step by thousandths, the
stay-down level by tens.

**A field's range is the rule core checks its setting by, from one place.**

- An operation's setting takes its range from its entry
  ([decision 0085](0085-an-operation-resolved.md)), and the relations the
  checks hold it to are held by the field too: a fine stepdown less than the
  stepdown, a radial range's ends within a turn of each other, a wall's
  stock to leave more than minus the tool's radius.
- Every other kind of thing, a model, a stock, a material, a setup, a
  fixture, an NC program, a tool and a machine, has its limits declared
  once in `job::limits`, each with the words that say it, beside the check
  that reads it; the field reads the same constant. The relations hold here
  too: a tool's lengths in their order from the tip, its diameter at least
  twice a bull nose's corner and wider than a cone's tip; a sheet's sides
  more than twice its border; a machine's fastest no slower than its
  slowest or what it is rated at.
- A test sets each number field of every panel, of every kind of operation,
  and of the tool and machine libraries just inside each end of its range,
  and then just outside, and holds core's checks to taking the first and
  refusing the second.

What the test found, core now checks as well: a work zero's offset is a
number; an operation's leads wherever they are given (a thread's and a
pocket's finishing passes used them unchecked); and a preset's stock to
leave beside leaves something of the tool, as an operation's does.

Three limits had been said differently in different places. Each is now one:

- **A ramp's angle** is more than 0 and less than 90 degrees, for an
  operation, a bore's entry and a tool's preset alike, as the checks always
  had it; the fields had stopped at 45, 89 and 89.9 degrees, numbers of
  their own. At 90 a ramp is a plunge, which is an entry of its own.
- **A spindle speed** is at least 1 revolution a minute, for a tool, a
  preset, an operation and a machine's fastest and rated speed. A machine's
  slowest is another setting, and may be 0.
- **A tool number** is at least 1, as T0 is no tool to most controls, for a
  tool and an NC program's own numbering alike. It has no most: the
  checks never had one, and the 9999 a field held it to was the panel's
  own.

**Choosing is one of four inputs**, in `ui::field::choice`, each ringed where
the keyboard is and reached by Tab where it stands:

- a **select**, a list that drops from it: Space or Enter drops it, Up and
  Down go through it, Space or Enter takes one, Escape closes it, and the
  keyboard goes back to the select;
- a **segmented** row for a few choices all in sight: Tab comes to the one
  chosen, Left and Right choose the one beside it;
- a **toggle**, a box ticked or not, which Space ticks;
- a value that may be **left out**: its field and a × beside it, or quiet
  words saying what is used without it, to click to give it.

A yes, a no or neither said is a segmented of three everywhere: a machine's
reversing spindle was one and a tool's centre cutting was a list, and three
short choices read better all in sight, one click away. The two choices made
as radio buttons, the units in Settings and a work zero's height, became
segmented rows. A group of settings that a box gives (stepping down in
levels, stock to leave for a finishing pass, leads) stays a toggle: it
brings several rows, and a × after them would have no row of its own.

Outside `ui::field`, the drag value, the slider, the single-line text edit,
the list that drops, the ticked box and the radio button are refused by the
lints, and a test holds every control that takes a value, in every panel, the
libraries and Settings, to being one of these, naming in a job's panels the
setting it edits.

**The job's unit is the unit shown and read.** A job is shown in its own
unit: its panels' fields, the view's readouts, playback, Analyze, and a
number typed without a unit. It is chosen at the top of the Job panel and
shown at the end of the job's tab. Settings' unit is the one a new job
starts in, and the libraries' unit. Files and programs stay in millimetres.

**Changing the job's unit keeps every formula.** Decision 0078 had a change
of the job's unit change what each bare number in a formula means, the log
saying how many now meant the new unit. Now that the job's unit is the unit
its fields show and read, people change it to look at a job in the other
unit, and that must not move a program. So `Job::change_unit` writes the old
unit into every place a bare amount was read in it: a number written bare
gets the unit (`stock_height - 6` becomes `stock_height - 6mm`), through
`+`, `-`, a minus sign, `Math.min`, `Math.max`, `Math.abs` and both
branches of `? :`; through a quotient into what is divided, never the
divisor (`(stock_height - 1.2) / 2` becomes `(stock_height - 1.2mm) / 2`);
through a product into the side that is not numbers alone where the other is
(`stock_height * 0.5`, `2 * (depth - 1)`), the left where both are, each only
where that side takes it without a wrap of its own; anything else bare there
(a product of two sides that read names, a power, a rounding, a function, a
setting's bare value) is multiplied by the unit (`(a * b) * 1mm`); a length
rounded to a whole number of the job's unit is rounded to a whole number of
the old one (`Math.floor(tool_diameter / 1mm) * 1mm`). A variable given as a
number becomes a length (`38` to `38mm`) where every reading of it, followed
through other variables, wants it as one; it stays a number where none does,
and where some do and some do not, those that do read it `name * 1mm`.
Formulas that read nothing in the job's unit are untouched character for
character. Every formula and variable is worked out before and after: the
amounts must agree to a billionth (relative, at least one absolute), and what
each setting's formula puts into its setting, after the ninth-place rounding
and a whole number's rounding, must be the same exactly; otherwise nothing
changes and the result says which formula and what it would have come to. A
formula that could not be worked out before is written by the same rule and
listed as unchecked. There and back leaves every value as it was; the text
keeps the units written.

## Left as it is

- Places in lists, a sheet's parts and an operation's surface groups, keep
  no formulas.
- Renaming a variable marks the NC programs that read it as out of date.
- Those two are the owner's to decide, and not part of this work.

## Amended 2026-12-10: where the unit is shown

The job's unit is no longer shown at the end of the job tabs: it is said
beside the Job row at the top of the tree, which shows the job's panel
where it is chosen ([decision 0075](0075-nc-programs.md), amended the same
day).
