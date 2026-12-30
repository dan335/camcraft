# 0136 — A job's machines hold its programs

**Status:** decided by the owner, 2026-12-29. No posted program changes, in its
text or its name. · **Milestone:** unreleased

Supersedes [decision 0135](0135-an-nc-program-is-added-by-its-machine.md); the
parts of [decision 0075](0075-nc-programs.md) that made an NC program a machine's
settings with a name of its own; and the parts of
[decision 0055](0055-a-library-of-machines.md) and
[decision 0077](0077-jobs-follow-their-libraries.md) on System machines.

## Question

An *NC program* was one machine's settings: which machine, a name of its own, and
a list of the setups it wrote. The machine itself stood in another table. So the
tree showed a machine and called it an NC program, the thing posted was a list of
programs, one setup that was not ready held back the rest, and a machine could be
given a second name in a job. What is a program, and what is a machine?

## Decision

**NC programs, then machines, then programs.** A *machine* is what is cut on. A
*program* is one setup cut on one machine, and is what is posted. Every program
is under a machine, since the machine's post processor decides what language it
is written in; that holds for a machine with no tool changer too.

### The job file

- **`[[machine]]` holds all of it**: its name, how its programs are made into
  files (`files`), whether they post by themselves (`auto`), what it is
  (`[machine.spec]`, the machine library's fields), and its programs
  (`[[machine.program]]`: `setup`, `wcs`, `folder`, `file`, `operations` and what
  was posted). There is no second table to name and no name of the program's own.
- **This is job format 8.** An older file is read into it. A machine nothing was
  cut on is dropped; two NC programs that shared a machine become two machines,
  the second called `router (2)`.
- **A machine has no description, and does not say what its spindle takes tools
  in** (added 2026-12-30, job format 9). Both were notes that nothing cut or
  posted read, and a machine's name already tells it from the others. Those in
  an older job or library are dropped. The ISO20, ISO30 and BT30 starts, which
  said nothing else but that tools sit in holders, went with them.
- **A machine's name decides nothing written**, so it is in no fingerprint and
  moves no toolpath: only what is read of a run, which names it, is read again.
  A fingerprint is taken another way for this, so what was posted before reads as
  out of date once.

### Machines

- **A machine is named in the machine library and nowhere else.** Renamed there,
  it is renamed in the jobs that follow it, its runs and what was posted kept.
- **A job has a machine once.** Choosing it again selects it. Two of one name
  from two libraries are told apart by a number.
- **A new job is on the library's machine where there is just one.** With several
  none is taken: a wrong guess is a program for the wrong controller. With none
  chosen the job can be designed and generated, not posted.
- **Making a machine asks for its name and its post processor**, both, and
  nothing more. No post processor is taken for granted. Everything else can be
  filled in later or never.
- **There are no System machines.** They were spindles and kinds of mill standing
  in a list of machines, each with a post processor it could not know. What was
  worth having of them is what a machine's settings can *start from*: tool
  holding, spindle and motion, each copied in and then the person's own. A job
  that has one keeps its copy, and posts as it did.
- **With no tool changer** the tool table stays empty and the tools are numbered
  1, 2, 3 in the order they are used. A controller that cannot change tools inside
  a program gets a file for each tool, which says which to fit.

### Programs

- **Each is posted by itself**, with its own Post, Show in folder and status. One
  that cannot be posted says why and does not stop the others. *Post all* posts
  every one.
- **Its folder is its own.** One added to a machine goes where the others there
  go, if that is one folder.
- **It is called by the file it writes.** A new one's file is named after the job
  and the setup, `bowl-Setup-1`, so two jobs in one folder do not want one file;
  with the machine's name too where two machines cut one setup into one folder.
  A name typed, and one already posted, is left alone.
- **One posted is known by its posting, not its name**: a setup or a machine
  renamed while its program is being written still has its files recorded.
- **A program is not posted over another's file of the same job**, whichever is
  posted first.

## What stays

The command line posts a job all or nothing, as a script that got half of one
would have to find out which half. `--machine` keeps it to one machine.
