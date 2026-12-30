# 0055 — A library of machines

> **Amended 2026-12-29** by [decision 0136](0136-machines-and-their-programs.md):
> The built-in System machines are gone, and a machine is made of a name and a post processor.

**Status:** decided, 2026-11-26 · **Milestone:** 0.14.0

> **Amended by [decision 0075](0075-nc-programs.md).** A machine is chosen for
> an NC program, not a setup: a setup is generated for each machine among the
> NC programs that write it.
>
> **Amended by [decision 0077](0077-jobs-follow-their-libraries.md).** The
> job's copy of a machine follows the library's, every field, whenever either
> changes, by an `id` the two share; nothing edits the job's copy, and a
> machine is edited in the machine library only. What follows of a job keeping
> copies the library does not change, and of a library change reaching a job
> only when the machine is chosen again, no longer holds.

## Question

A setup names the machine it is cut on: what holds a tool that has no holder
of its own ([decision 0021](0021-shank-and-holder.md)) and how the machine
moves ([decision 0053](0053-how-a-machine-moves.md)). The app offered only the
built-in spindles on a setup's Post tab, copied into the job when chosen, and
the person's own figures lived only in that job's copy: a second job on the
same router meant typing its nose and motion in again. Asked where machine
information is set, the owner answered that it needs a machine library
like the tool library. What is a machine library, and what does a job keep
of a machine chosen from it?

## What was known

- **The tool library.** The person's tools live in one file in their app-data
  folder, `tools.toml`, saved as they edit whenever every tool checks clean,
  with undo and redo, beside the System library of built-in bits that cannot
  be changed and is copied out of. A tool chosen for an operation is copied
  into the job, never linked: an identical copy the job already has is used
  again, and one that differs from the job's of the same name goes in under a
  free name, `name-2`, the job's own left as it was.
- **Why a job copies.** A job's checks, its times and the programs posted
  from it are what was verified. A library edited later, or a job opened on
  another computer whose library is different or empty, must not change what
  the job means. A job file holds everything it needs, so it can be shared.
- **A machine is small.** A description, what its spindle takes, whether its
  tools sit in holders of their own, its nose as segments, and optionally how
  it moves. A hobbyist has one machine, or two; nobody has dozens.

## Decision

**The person's machines are a library of their own, beside the tool
library and built like it.** One file, `machines.toml` in the same app-data
folder (`CAMCRAFT_MACHINE_LIBRARY` to put it elsewhere), each machine the same
`[machines.<name>]` table a job keeps, so a library machine drops into a job
unchanged (`camcraft_session::library::machines`). It is saved by the tool
library's rule: when an edit is finished and every machine checks clean, by
the one check a job applies to its machines (`Machine::fault`), so the library
never holds a machine a job would refuse. A file that could not be read is
never written over. Edits undo and redo as the tool library's do, by the same
`Edited` keeping of a library's history.

**The built-in machines are its System machines**: shown under the
person's own, read-only, never written to the file, copied out to be
changed. A machine is edited in the app's *Machine library* window, opened
from the View menu beside the tool library: its name, description and
spindle, whether its tools sit in holders of their own, its nose as segments
(the tool editor's holder segments, and a drawing of the nose holding a bit
for scale, the tool library's drawing), and how it moves (the card a setup's
Post tab shows). A nose starts from a System machine's and a motion from a
kind of machine, so nothing needs measuring before it is of use.

**No folders.** Machines are few; a flat list, the person's and then the
System ones, is all a person looks through.

**A setup copies its machine in, as an operation copies its tool.** The
Machine row offers *Not said*, the job's own machines, the person's library
and the System machines, each under a heading. A library or System machine
chosen is copied into the job: an identical copy already there is used,
and one that differs from the job's of the same name goes in under a free
name, the job's own kept. The job's copy is what the setup's Motion card
edits, as before, and what every setup naming it shares. A change in the
library reaches a job only when the machine is chosen for it again.

**Nothing changes in the job file or in any program.** A job written before
the library reads and runs as it did; its machines are its own, whatever the
library holds.

## What is not yet

As with tools, a job's copy that differs from the library's of the same name
is not flagged, and there is no way to bring a library change into a job but
choosing the machine again. A machine says nothing yet of its controller
(the post a setup uses is chosen apart), its travel, its spindle's speeds,
or where it goes for a tool change.

## Amended 2026-12-10: where the window is opened

The Machine library window is opened by the **Machines** button at the right
end of the line of job tabs, beside **Tools** and **Settings**, no longer from
the View menu; the button is lit while the window is open, and closes it.
