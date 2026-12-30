# 0077 — A job's tools and machines follow their libraries

> **Amended 2026-12-29** by [decision 0136](0136-machines-and-their-programs.md):
> A job follows a machine's name too, and there are no System machines to follow.

**Status:** decided, 2026-12-03: the owner chose to always follow the library,
and that a machine is edited in the machine library only. Done: ids, following,
linking a job made before ids, the panels. · **Milestone:** 0.16.0

Amends [0055](0055-a-library-of-machines.md) and
[0075](0075-nc-programs.md), which had a job keep a copy of each tool and
machine that nothing in a library changed.

## Question

The owner generated a program whose checks said a tool's holder would run
into the stock, made the tool's stickout longer in the tool library, and the
check neither ran again nor cleared. A job kept its own copy of each tool,
taken when it was picked, and the only tool editor is the tool library's: an
edit there never reached the job's copy, so nothing the job was made from had
changed. The same held for machines, whose copy in the job was edited on the
NC program's panel (its *Motion* card), the only place it could be. How does
an edit in a library reach the jobs that use it?

## What was known

- **Why a job copied.** A job's checks, times and programs are what was
  verified; a library edited later, or a job opened on a computer with
  another library or none, was not to change them, and a job file is complete
  in itself so it can be shared ([0055](0055-a-library-of-machines.md)).
- **A name says nothing lasting.** Tools are renamed and moved between
  folders, on this computer or on another sharing the library folder; a job's
  copy can be under a name of its own (`flat-6-2`) where the job had another
  tool of that name.
- **What says a program is current.** An NC program's fingerprint
  ([0075](0075-nc-programs.md)) is a hash over everything that decides its
  files, the tools named among them, written out whole; a run's inputs are
  compared the same way to say an operation is out of date.

## Decision

**Always follow the library.** Asked how a library edit should reach jobs,
the owner chose that it always does: open jobs follow at once, and a job
opened later takes the library's tool as it is now, without asking. He was
told an old job's programs can then change just by its being opened, its NC
program's dot going amber, and chose it knowing that.

**Each library item has an id.** A tool and a machine may carry `id`, an
optional key kept in the library file and in every job's copy, which says
which library item the copy is of, however it is renamed or moved. It is given
when the item is made in the app (new, duplicated, copied out of the System
library, imported from a CSV: each another item, with an id of its own) and,
to an item that has none, when a job first uses it. The System library's bits
and the built-in machines have a fixed id made from their name,
`system:<name>`, never written to a library file. Two items of a file edited by
hand with one id: the later ones are read as having none, and the library's
status line says which; nothing is guessed. An id is sixteen hex digits from
the random keys the system gives each program for its hash tables, the time
and a count.

**Following.** For each tool and machine of a job that has an id: where the
library, the person's or the System one, has that item, the job's copy is made
equal to it, every field, its tool number and presets included; where it has
not, the copy stays as it is and its panel says it is not in the library;
where the library could not be read, nothing follows, and the job's log says
so once, not every frame. It holds whenever the job or the library in memory
changes: a job opened, an edit in a library window once it is finished (a
value half typed is not followed keystroke by keystroke), a library read
again or kept in another folder, an undo or redo of a job edit. It is no edit
to undo: it is made in the jobs kept to undo and redo to as well, so an undo
never brings an old copy back. The job wants saving, and its log says, one
line an item, what changed: `tool 'flat-6' follows the tool library:
stickout 25.0 → 40.0`.

**A job made before ids** has each tool and machine with no id linked, as it
is opened, to the library item of its name: the person's library first, then
the System one; where several of the person's tools share the name, the one
with the same cutting geometry (kind, diameter, corner, angle, tip) if exactly
one has it; otherwise it is left unlinked, and the log says why. The library
item is given an id where it has none, the library saved once for all of
them. From then the copy follows. Linking is no edit to undo either.

**What decides a program.** The id decides nothing cut or posted. The
fingerprint leaves it out of the tools and machine it is taken over, so a job
posted before and merely linked stays green, and `WHAT` is unchanged; a run's
inputs leave it out, so linking regenerates no operation. A real change that
arrives by following, the stickout, makes the operations using the tool out of
date and their NC programs' fingerprints differ, through what already did.

**Amended 2026-12-26:** a tool has no number any more, and *Renumber* is gone. A
machine's tool table follows the machine library as the rest of the machine does
([0132](0132-tool-numbers-are-the-machines.md)). What this record said:

**Tool numbers** follow the library like every other field. The Tool tab's
*Renumber*, for a tool the job follows, gives the library's tool the number,
which the job then follows; for one of no library tool, the job's copy, as
before. A System bit's number cannot be changed: the button is greyed and says
to copy the bit to the person's library.

**Presets.** An operation copies a preset's values when the preset is chosen;
those stay the operation's and do not follow a preset changed later. This
piece does not change that.

**The machine is edited in the machine library only.** The NC program's
*Motion* card is gone: a machine is edited in the machine library, whose
*Motion* tab is where how it moves is said. The *Machine* row stays, to choose
the machine; under the form the panel says whether the machine follows the
library, with **Show in machine library**, or, for a machine of the job's own
or one no longer in the library, **Add to machine library**, after which it
follows. An operation's Tool tab says the same of its tool, with **Show in
tool library**.

**Amended 2026-12-07: a machine is made in the library, not from a job.**
*Add to machine library* is gone. Beside a machine of the job's own or one no
longer in the library the panel has **Open machine library** instead: a
machine is made there and then chosen on the panel, and the job follows it.
The owner's choice: one way to make a machine, in the place it is edited.

**The command line reads no library.** `camcraft job` reads the job file as it
is: a job file is complete in itself, and is run where there is no library, as
the held jobs are and as another computer may. Considered and kept so.

**Format.** `id` is a setting added whose leaving out means what files meant
before, so the format stays 2 and its record of defaults is recorded again
with the two keys ([migrate.rs](../../crates/camcraft-core/src/job/migrate.rs)).
A 0.15.0 build refuses a job or a library file that has the key, saying
`unknown field 'id', expected one of 'kind', …` at its line; it does not write
over a library file it cannot read.

## What was considered

- **Copies, as before.** What was verified stays verified, but an edit in the
  library, where the only editor is, never reaches the job: the owner's case.
- **Asking on open** whether to take the library's changes. Another question a
  person must understand to answer, and a job open while the library is edited
  would still not follow.
- **An Update button** on a job's tool. The owner would have to know the copy
  is stale to press it, which is what went wrong.
- **Editing the job's copy in the job**, as the NC program's Motion card did.
  Two places to edit one tool or machine, which differ without saying so.
- **Following by name or folder path.** Tools are renamed and moved, on another
  computer too; a name a job gave its copy (`flat-6-2`) names nothing in the
  library.

## Not solved

- **The item's name in the job does not follow the library's.** The brief
  asked for it where the job has no other item of that name, and allowed
  stopping at the job's own name if it tangled. It does: a tool's name is in
  every operation that uses it and in the NC program's fingerprint, so a
  library rename would turn every NC program using the tool amber, its programs
  byte for byte the same (the posts write the tool's description, not its name),
  unless `WHAT` changed, which turns every program amber once; and a machine's
  runs are kept by its name in the app, beside the run inputs that say a result
  is current, which would have to be carried through as setup renames are. The
  job keeps its name, and its panels say the library's.
- **Older builds** refuse a file with `id` with serde's message, not one saying
  a newer camcraft wrote it.
- **A job opened while its library could not be read** is not linked by name;
  it is linked when opened again once the library reads.
- **Two copies of one library item in a job** both follow it; nothing makes
  them one.
- **Presets chosen for an operation** keep the values copied then.
