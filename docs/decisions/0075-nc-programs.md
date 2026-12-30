# 0075 — NC programs: what is a machine's is kept apart from what is cut

> **Amended 2026-12-29** by [decision 0136](0136-machines-and-their-programs.md):
> What it calls an NC program is a machine, `[[machine]]`, and each setup on it a program posted by itself.

**Status:** decided, 2026-12-02: the owner settled the model, the job format
and the app's part of it. Done: the job format, the run, posting, the
fingerprint and the command line, and the app's Outputs group, its panel,
posting by itself and results for each machine. No program a job already posts
moves. · **Milestone:** 0.15.0

*Superseded in part 2026-12-06* by
[decision 0081](0081-the-post-is-the-machines.md): the post is the machine's,
not the NC program's, and an NC program names its machine, always (format 3).
What follows says how it was decided then.

*Superseded in part 2026-12-16, awaiting the owner's word,* by
[decision 0112](0112-a-job-knows-the-files-it-wrote.md): a job records the
files it writes, an NC program is current only where they are still as it
wrote them, and a posting writes over or removes only those. That replaces
"the dot is of the job as it is loaded, not of the files on disk" as far as
the programs it wrote go, and "comparing with the file on disk" under *What
was considered*. No model file is watched, as decided here.

## Question

A setup carried its own post processor, work offset, machine and whether its
programs were one file or one for each operation, and programs were written
from the Setup menu into a folder asked for each time. So a setup could only
be cut on one machine, and nothing recorded that a program had been written,
so nothing could say it was out of date. Where does what belongs to a
particular machine live, and how does a job know its programs are still what
it makes?

## What is decided

**Setups and operations are generic.** A setup says how the part sits, where
its work zero is and what is cut; it can be cut on any machine.

**Everything about a particular machine is in an NC program**, the job's, not
a setup's: its post, its machine (the job's copy, which holds a tool that has
no holder of its own and says how the machine moves), the work offset each
setup is cut at there, where its files go and how they are named. A job has
one for each machine it is cut on ("Masso", "Avid"); each lists the setups it
writes and, of each, the operations it takes, all of them where it does not
say, those added later too.

```toml
[[output]]
name = "Masso"
post = "masso"                    # a built-in name or a profile file
machine = "ISO20 ATC spindle"     # one of [machines.*]; optional
folder = "nc"                     # relative to the job file, or absolute
files = "per-setup"               # or "per-operation", the default
auto = true                       # post when generated and passed; default off

[[output.setup]]
name = "bowl"                     # a setup of the job
wcs = 54                          # the default
file = "bowl"                     # default: the setup's name
operations = ["adaptive", "3d-spiral"]   # left out: all, and new ones too
posted = "9f2c…"                  # fingerprint of what was last written
```

A setup's `post`, `wcs`, `programs` and `machine` are gone, with no alias
kept. Defaults are left out when a job is written, as every other key's are.

**Job format 2**, with one step from format 1: the setups of a format-1 file
become NC programs, one for each different post, machine and `programs` among
them, in the order the first setup of each comes in, each named after its
post (a profile file by its name, without its folder or extension; a second
of the same name numbered, `masso 2`), each listing its setups with their
work offsets, their files named after them, and writing them as the old
`programs` said, into the job file's folder. So every program a format-1 file
posts is posted again under the same name, byte for byte: the fixtures kept
in format 1 are held by the golden hashes through this step, on Windows and
Linux, and the two examples, written anew in format 2, by the same hashes.
Format 1's defaults stay recorded in `job-defaults/version-1.txt`; format 2's
are `version-2.txt`.

**What a setup makes is of the setup and a machine.** The machine changes the
moves, not only the checks, in two cases a person asks for: an operation
whose shank and holder are kept off the part (its holder mode not Off), where
the nose trims areas, pulls passes away and lifts links; and adaptive
clearing fed from the cut, whose feeds are capped by the machine's speeds.
The shank, holder and nose check (CC108, CC216, CC217), the times on the
machine and the chips (CC236 to CC246) always depend on it. So the engine is
given the machine as an argument, never asks a setup for one, and a setup is
generated once for each machine among the NC programs that write it, once for
no machine where none does. Two NC programs on the same machine share one
run. A run says which machine it was for, and posting refuses a run for
another machine than its NC program's.

**Posting is by NC program**: its post, each setup's work offset, its folder
and its names; one file for each setup, `<file>.<ext>`, or one for each
operation, `<file>-NN-<operation>.<ext>`, numbered by the operation's place in
the setup, of the operations it takes. An NC program replaces its own files
without asking; a setup that failed its checks is refused unless the person
insists, as before; two files of one name are refused before anything is
written.

**The fingerprint.** For each setup an NC program writes, a SHA-256 over a
canonical writing out of everything that decides its files: of the NC
program, its post (a built-in by name, a profile file by its content), its
machine (by name, and the machine itself) and how it writes files; of its
entry, the work offset, the file name and the operations it takes; of the
job, the tolerance, the setup with its operations up to the last one written
(each one before it cuts the material it cuts; none after changes it), the
tools those operations name, the stocks it starts from, and each model by its
file's content, not its path or date, a box by its size. Not the camcraft
that wrote it. It is recorded as `posted` when the files are written by the
NC program itself: `camcraft job --post` records it in the job file it read.
An NC program is current when every setup it writes has the fingerprint
recorded, out of date when any differs, and not output when none is recorded;
this needs no run, so it is known as soon as a job is read. It is the same on
every system and in every session for the same job and files: a test holds
one fingerprint to its value.

**The command line.** `camcraft job` runs what the NC programs ask. `--post`
writes each NC program into its own folder and records what it wrote;
`--out DIR` writes them all into one folder instead and records nothing;
`--output NAME` keeps to one NC program; `--setup`, `--profile` and `--force`
are as before (a program written with `--profile` is not its NC program's,
and nothing is recorded).

**A file name typed** for a setup may hold letters, digits, `-` and `_`,
which every system's files and every post's comments hold; one left out is
the setup's name with anything else made `-`, as programs were always named,
so no program named after a setup moves.

## In the app

**The tree has no row for the job.** Its roots are Models, Stocks, Setups and
Outputs. The job's row was the only way to the job's panel (its file,
tolerance and tools), so a click on the tree's empty space selects the job,
and with nothing selected the panel is the job's.

**Outputs** holds the NC programs: added, removed, copied, renamed and moved
up and down, each an edit to undo named as the others are (*add NC program
masso 2*, *post of NC program router*); a setup or an operation renamed or
removed is carried through them as part of that edit. Each has a dot by the
fingerprint's rule: filled in the Ok colour when every setup it writes has
`posted` equal to its fingerprint now, hollow in the Warn colour when one
differs, hollow in the border's colour when none has one, a spinner while its
files are written. Under the pointer it says which, and, out of date, what
changed where it can be told: from the job as it was written in this session,
the first operation that changed, or the NC program's settings, the
tolerance, the setup, or what it is made from; across sessions only which
setup. The fingerprint is worked out again when the job changes or what is
loaded does, from what is in memory, reading nothing (amended 2026-12-03, see
below).

**The dot is of the job as it is loaded, not of the files on disk** (amended
2026-12-03). It was first worked out again every two seconds as well, each
model file's size and date asked and its content read again where they had
changed, all on the window's thread: on a slow network share that froze the
window, and on one asleep or gone it hung it until the system gave up, every
two seconds. Yet the app never loads a model again while its job is open, so
a file changed on disk could only turn a dot amber for a change the toolpaths
on screen had not taken up. Now a model's content is the SHA-256 of the bytes
its reader read when it was loaded, taken there, so each file is read once,
by the worker that loads it; it is the same hash the command line takes of
the file, so a program posted by either is green in the other. A machine
profile file is read by the worker when an NC program first names it (as the
job opens, or the post is set to a file, which reads it again), and as part
of posting; never polled. What is recorded when an NC program is posted is
of what its programs were made from: each model as it was loaded, the profile
as it was read to render them; `camcraft job --post` records the models as it
loaded them too. A model not loaded yet, or that failed to load, leaves its
NC programs' standing not known: a hollow dot in the faint text colour,
saying which model, never green, and never posted by itself. So a model file
replaced on disk while its job is open changes no dot until the job is opened
again, when the model is loaded again and its toolpaths follow it: the dot
says whether the programs are what this job, as loaded, makes.

**Its panel** has its name; where it stands, with Post (greyed with the
reason where it cannot be written) and Show in folder; its post, machine
(with how it moves, as a setup's Post tab had, until decision 0077 moved that
to the machine library), folder, programs and *Post automatically*; and every setup of the job, ticked where it writes it, with
its work offset, file name and operations, all or ticked one by one. A new
job has one NC program, named after its post, beside the job; a setup added
is ticked in every NC program that wrote every other setup, and in none else,
and the setup's panel says in a line which NC programs write it, each a link,
or that none does, with a link to Outputs. The setup's Post tab, the Setup
menu's Post… and Post all…, and the folder asked for each time are gone: what
they edited and did is the NC program's.

**Posting from the app** writes an NC program's files into its own folder
and records `posted` in the job, as `camcraft job --post` does. That changes
the job, which then wants saving, but it is no edit to undo: it is recorded in
the jobs kept to undo and redo to as well, so undoing an edit made after it
comes back to green, and no result goes out of date (what a run is made from
does not include it). An NC program with *Post automatically* writes itself
once every setup it writes has been generated for its machine and passed its
checks, and it is out of date or not output: noted in the log, never where a
check failed, never with a question; one whose writing failed waits until the
job changes.

**Results for each setup and machine.** A setup is generated once for each
machine among the NC programs that write it, each run kept apart, so an NC
program on a second machine is posted from its own machine's run. The view,
the checks, playback and Analyze show the selected NC program's machine's run
where it writes the setup, else the first NC program's; the tree says which
beside the setup where there is more than one, and the setup's dot is the
worst of its runs. A run is out of date by what it was made from for its own
machine, so changing one NC program's machine leaves another machine's
results as they were.

## What was considered

- **An Output inside each setup.** It keeps one machine per setup, which is
  what was to be undone, and a setup cut on two machines would be written
  twice over.
- **Comparing with the file on disk.** Whether a program is current is about
  the job, not about a file someone may have moved, edited or deleted; and a
  file written by another build differs in its build line alone.
- **Watching the model files** (tried first, and taken out 2026-12-03): every
  two seconds, on the window's thread. It froze the window on a slow network
  share, and could only see a change the toolpaths on screen had not taken up.
  Reading on a worker instead, still polled, would keep a dot saying something
  about a file the job as loaded is not made from.
- **The indicator kept for a session only.** Tomorrow it would say nothing;
  recorded in the job, it is still green if nothing changed.
- **The machine left on the setup.** Then an NC program on another machine
  would post a run made for the wrong one: the nose and the machine's speeds
  change the moves.
- **Sharing passes between machines** where no operation depends on the
  machine (holder mode Off, no feed from the cut). Left at first, a setup cut
  on two machines being generated twice; done since (amended below,
  2026-12-03).

## Not solved

- **Tool numbers per machine.** Tool numbers stayed the job's, one for each
  tool; a tool table per machine was a design of its own. Solved 2026-12-08
  (amended below).
- **A folder that differs between computers.** An NC program's folder is
  relative to the job or absolute; a job shared between computers whose
  folders differ needs one relative to it.
- **What changed, across sessions.** The fingerprint says that a setup
  changed, not what: the app named the operation only for what was written in
  the same session. Solved after 0.19.1 by a fingerprint of each operation
  written, recorded beside the setup's ([0083](0083-metals.md#left-at-0190-as-built-after-0191)).

Amends [0074](0074-one-program-for-a-setup.md) (one file or one for each
operation is an NC program's `files`, not a setup's `programs`) and
[0055](0055-a-library-of-machines.md) (a machine is chosen for an NC program,
not a setup).

**Amended by [decision 0077](0077-jobs-follow-their-libraries.md),
2026-12-03.** The NC program's panel has no Motion card: the job's copy of its
machine follows the machine library's, where a machine is edited, and the
panel says under its form whether it does, with a way there or to add it. The
fingerprint leaves out which library tool or machine each is (`id`), so a job
merely linked to its libraries stays current; `WHAT` is unchanged.

**Amended 2026-12-03: what a machine cannot change is worked out once.** A
machine changes an operation's moves only where its Shaft and Holder keeps
the rest of the tool clear of the material (a machine's spindle nose is the
rest of a tool with no holder of its own) or adaptive clearing feeds from the
cut; anywhere else only what is read of the moves differs: what the shank,
holder and nose meet (CC108, CC216, CC217), the times on the machine, the
chips. The engine says which (`camcraft_core::run::machine_shapes`, beside
the code that reads the machine, which reads it for the moves only through
it; a test fails where the machine is read anywhere else in the run). A
setup's run for a second machine takes from a run for the first every
operation up to the first the machine can change, kept as it was made
(`Plan::Keep`, the route a stock's material changed takes, decision 0061),
and reads it anew: where the second machine holds the tool otherwise, what
the rest of the tool meets is swept again along the kept path through the
material before it (`held_anew`). After that operation, each whose passes
work from the part alone has them linked again (`Plan::Relink`), and the rest
are worked out for it (the session's store, decision 0086, which the app and
the command line share; the passes kept for each machine are found from
either where the machine cannot change them). A
machine edited is followed the same way: a run made before is out of date,
and made again keeps what the machine cannot change. The app makes one
machine's run of a setup at a time where they share, the machine shown
first, and an asked-for run waits for the other to finish; the command line
and the golden tests take the same plans. The second machine's run is held,
by tests, to be the run worked out afresh for it: the same moves, contacts,
warnings and checks.

Measured on the rail jig (`run::tests::two_machines_timed`, release build,
this PC shared with other work, so each figure is good to a few seconds):
two machines, one with a 40 mm nose that meets the block, one without, the
roughing tool held 10 mm out. With no trimming, both machines took 57 s
before (25 s and 32 s) and 48 s now: the second keeps both operations, but
sweeping the wide nose along their paths again to read what it meets takes
23 s of its own, most of what working them out took. A machine that holds
the tool as the first does (the same nose, or a tool with a holder of its
own on two machines without tool changers) has nothing to sweep again: the
run keeping every operation took under a second. With the finish trimmed,
the finish is worked out for each machine and the roughing kept: 60 s
before, 51 s now.

**Amended 2026-12-26: a tool has no number of its own.**
[Decision 0132](0132-tool-numbers-are-the-machines.md) gives machines a tool
table and takes the number out of the tools, so the job's own numbers below, and
the rule for when two of them may clash, no longer hold.

**Amended 2026-12-08: each machine may number the job's tools.** A tool's
`number` is the job's, and the one it is posted under on a machine that says
nothing else of it; a machine's `tool_numbers` give a tool of the job, by
name, the number that machine's changer keeps it under. One function reads
them (`Job::tool_number_on`), and everything that writes a tool's number
into a program asks it: the tool change and length offset, the tool list in
a program's head, the name of a file for each tool, and the panel's list of
the files it writes. A run carries each tool's own number, and the numbers
are put on its operations only as they are posted for a machine, so they are
in no stage key ([decision 0086](0086-a-run-is-kept-by-what-each-stage-is-made-from.md))
and nothing is made again for them; the fingerprint takes each tool under
its machine's number, so a change puts only that machine's NC programs out
of date, and a job whose machines give none is fingerprinted as before. The
numbers are the job's, not the machine library's: a machine that follows the
library keeps them.

*Which numbers may clash.* On each machine an NC program posts for, two
tools its NC programs write may not come to one number as it numbers them. A
machine's table may not name a tool the job lacks, nor give a number 0. The
job-wide check, two used tools sharing a number of the job's own, stays,
across every setup, unless the job has NC programs and every machine they
post for numbers the two apart. Considered: dropping it for the per-machine
check alone, which is exact for what is posted, but would let a job with no
table pass where it failed before (two setups on two machines, or a setup no
NC program writes, sharing a number), when a job with no table was to be
checked as it was; and keeping it whole, which would refuse a job whose every
machine keeps its two tools apart, so the table could not do what it is for.
The rule chosen is the simplest that does neither: with no table nothing
parts two tools, and the check is as it was; a pair is let through only where
no program could post them under one number. It may refuse a pair one
machine leaves alike though that machine posts only one of them; the
per-machine check would pass it, and renumbering the job's own is the way
out.

## Amended 2026-12-10: the tree has a row for the job

The owner asked for the job's own row at the top of the tree, in place of
the unit at the end of the job tabs, which chose the job but did not show
its panel while playing back with the Info tab or analyzing. The Job row
comes first, its unit beside
it, with no twisty; choosing it shows the job's panel, which since
[decision 0093](0093-what-is-shown.md) is so whatever else is on. A click
on the tree's empty space still
selects the job. "The tree has no row for the job" above no longer holds.

## Amended 2026-12-10: the group is called NC programs

What a person reads now says **NC programs** where it said Outputs: the
tree's group, its panel, and the setup panel's link to it. The job file keeps
`[[output]]`, and the code keeps its names (`Selection::Outputs`, the
core's `outputs`), so nothing in a job or a program changes. "Outputs" above
names the same group.
