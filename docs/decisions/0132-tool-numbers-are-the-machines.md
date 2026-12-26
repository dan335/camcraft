# 0132 — A tool's number is its machine's

**Status:** accepted; built 2026-12-26 on branch `tool-table`
· **Milestone:** unreleased

Amends [0075](0075-nc-programs.md), whose machines numbered a job's tools over
the tools' own numbers, and [0077](0077-jobs-follow-their-libraries.md), whose
tools' numbers followed the library.

## Question

A tool's T number could be set in three places: on the library's tool, which
every job copied; from a job, with *Renumber*, which changed the library and
so every other job; and on an NC program's machine, for one job. Two library
tools could have one number with nothing said until a job used both, which was
then refused. Copies of a cutter kept for another material each had a number to
keep alike. Which of them says what is in the machine?

## What a number means

It is the name a control knows a loaded tool by. `T3` picks the tool, and the
control's table gives its length under 3. With a fixed changer it is most often
the place in the changer; some controls keep the two apart, and some have no
table at all, where the number is only a label. So it is a fact about a machine
as it is set up, and never about a cutter.

## Decision

**A tool is a cutter; the machine says what number it is loaded as; the job says
which cutter each operation uses.** In a job, tools and numbers may be changed,
and that never changes the machine.

1. **A machine has a tool table**, `tool_table`: a number, and the cutter held
   under it. One number holds one tool because the table is a map by number. It
   is the machine's, in the machine library, and a job's copy of the machine
   follows it as it follows the rest of the machine.
2. **A tool has no number.** Not in the library, a job, the System library or an
   imported CSV.
3. **A tool's number on a machine** is, in this order:
   1. the one typed for this job (`tool_numbers`);
   2. the machine's table's;
   3. the one the job was given before (`given_numbers`);
   4. one above the highest in the table and the job.

   `Job::tool_numbers_on` is the one place that says so, for every tool at once,
   with where each number came from. `Job::tool_number_on` asks it of one tool.
4. **A tool not in a table in use is numbered and warned of** (CC264), never
   refused.
5. **A program lists its tools at its top**, each once, in the order of their
   numbers, under the words it uses again where it changes to each.

## What an entry holds, and why

An entry is the library tool's id, its name in the library, and its cutter's
shape: kind, diameter, corner, angle, tip and thread pitch.

- **A job must post the same on a computer without the library**, so the entry
  cannot be only a reference to a tool that is looked up elsewhere.
- **The id** finds the tool itself, whatever it is called or shaped now.
- **The name and the shape** find a copy of it. People keep one cutter in several
  folders, with presets for a machine or a material: they are one cutter, and
  all are T3 if one is. Neither is enough alone: two makers' 1/4 inch end mills
  have one shape, and `flat-6` is what many people call many cutters.
- **The name** is also what a person is told: "T3 is the 1/4 upcut".
- **Nothing else.** Flutes, lengths, speeds and presets do not tell cutters of
  one name apart, and a whole copy of the tool would be a second one to keep
  alike.

The library tool itself is looked for over the whole table before a copy of it
is; where several entries are the tool, the lowest number is taken.

A job may call its copy of a library tool something else: the second `flat-6` a
job takes is `flat-6-2`. Reading the `-2` off would be a guess, as a tool may be
called that in the library. So the job's copy says what the library calls it
(`library_name`) where that is not its own name. It is set as the copy follows
the library, decides nothing cut or posted, and is in no fingerprint.

As a job's machine follows its library, the names and shapes in its table are
brought up to date from the tool library, by id. An entry whose tool is gone from
the library stays: the cutter is still in the machine.

## Given numbers

A tool that is neither typed a number nor in the table gets one above every
number of the table and of the job on that machine, in the order the job's
operations first use the tools, then the rest by name. The first free number was
not taken: a gap in a table is often a place in the changer that is empty for a
reason.

The app keeps such a number in the job, so that using the tools in another order
or adding one does not renumber the rest. It is kept apart from a typed one, so
that when the tool is loaded on the machine later the table's number takes over.
It is no edit to undo, and keeping it does not make a job unsaved, as the same
number is worked out from the same file.

A given number is worked out again in one case: another cutter of the job now has
it, typed or from the table. Otherwise the job would be refused for two tools
under one number when nobody had typed either.

`camcraft job` keeps nothing: it works the numbers out the same way from what the
file holds.

Copies of one cutter share a number that is worked out, as they share the
table's.

## The check

CC264 warns where the machine's table has something in it, the post uses numbers
(its control changes tools or looks up a length by them), and the number a
program uses holds another cutter there or the tool is not in the table. It never
fails a job: a person may load the tool by hand before running. An empty table is
not in use, so a person who keeps none is never warned.

It is worked out from the job and the table alone and is in no stage of a run, so
it follows a change without generating anything.

## What a tool is called to the operator

The program already named the tool at each change by the tool's description. The
list uses the same words. A tool with no description is now named by its name in
the job, in both places, where the change said nothing before: "T3" alone tells
an operator nothing. The description was kept over the name because it is written
for the operator, says what a name such as `flat-6` leaves out, and is what
programs have said until now.

## Fingerprints and stages

Numbers are in no stage key: changing one generates nothing again. A setup's
fingerprint takes the number of each tool its programs write, and no longer the
number of a tool only an earlier setup or an unwritten operation uses. Nothing
else of the table is in it. So a program is out of date when a number or a cutter
it writes changes, and not when something else in the table does. A setup posted
by an earlier build reads as out of date once: its programs have no list of tools,
and its numbers may be others.

## Old files

- **Job format 7.** A format-6 file opens with its tools' numbers dropped, and
  says so. The numbers typed for its machines are kept. A held default did not
  change, but a file that says `number` is refused by format 7, so it needs a
  step.
- **`tools.toml` has no version.** A tool's `number` in it is left out as it is
  read, and nothing else is. The file is written without them when it is next
  saved.
- **No conversion.** The owner chose to fill the table by hand rather than from
  the old numbers, which disagree with each other.

## Two tools under one number

A job is still refused where two cutters its NC programs write on one machine have
one number. Only numbers typed for the job can do that now, or a typed one and the
table's. The refusal of two tools with one number of their own is gone, with the
rule that let such a pair pass where every machine numbered them apart.

## The machine library's page

The table is edited on the machine's Tools tab and nowhere else. Three rules are
the page's:

- **Typing a number another tool has swaps the two**, and says so. Refusing it
  would make a person find a spare number to move one through; dropping the other
  tool would lose it.
- **The number is typed, never dragged or stepped** (`Number::typed_only`). Those
  write every number on the way, and each would swap with the tool that has it.
  The same holds in an NC program's list, where a number passed on the way would
  make the job give its tool another.
- **A library tool is loaded once.** A second row of it would leave its number to
  be the lower of the two. Copies of it, with presets of their own, may each be
  loaded.

A tool added goes one above the highest number, for the reason a given number
does.

## Nothing in a job writes the machine library

An NC program's panel lists its tools and says how each stands on the machine. A
number typed there is `tool_numbers`, the job's. A test does each thing a job's
controls can do to a tool, a number or a machine and holds the machine library,
in memory and on disk, to what it was
(`no_control_of_a_job_writes_the_machine_library`).

## Replace tool

It uses another tool in the operations of a job that use one, all or those
ticked, as one edit. One function does it (`document/replace.rs`): on a copy of
the job for the dialog to show, and on the job when it is asked for, so what is
shown is what happens.

- **What an operation cannot do** is what the job's check refuses
  (`Operation::cannot_use`), asked with the new speeds and feeds. Such an
  operation starts unticked and may be ticked, as the person may mean to change
  its settings next. One that bores pins' holes with a tool that cannot is fixed:
  the app would choose its tool again.
- **Speeds and feeds** are chosen as a new operation's are
  (`presets::choose`), but a tool's first preset, for no stated reason but being
  first, is not taken over values the operation already has. Without one the
  operation keeps its own, and the old tool's spindle speed is written in where
  it had left the speed to the tool.
- **What the person set** is what differs from the operation as it would be new
  with its old tool and preset, of the settings a preset can set. A value left
  out is not one a person set. It is put back after the preset, formulas too.
- **The number.** Where the machine has the new tool loaded, that is its number.
  Otherwise it takes the old tool's, typed for the job, where no program on that
  machine writes the old tool any more: the cutter is most often changed in the
  same place. Where one still does, or a copy of the old cutter has the number,
  the new tool is given a number of its own, so that two cutters never share one.
  A tool the job already used keeps the number it had. An old tool still in use,
  typed the number the machine has the new one under, gives it up, and the dialog
  says so.

Where a machine's table now holds another cutter under a number a job uses, the
list says so and offers that tool. Changing it unasked would change toolpaths
because of an edit made for some other job.

## Considered

- **Turning the old numbers into a first table.** In a library where a cutter is
  copied into several folders, several tools had each number. Which one is in the
  machine is not known.
- **Refusing a job whose tool is not in the table.** It would stop a person who
  fits a tool by hand for one job.
- **A box in a job that also writes the machine's table.** The owner said no: what
  is done in a job stays in the job.
