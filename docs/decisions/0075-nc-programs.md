# 0075 — NC programs: what is a machine's is kept apart from what is cut

**Status:** decided, 2026-12-02: the owner settled the model and the job
format. Underneath (the job format, the run, posting, the fingerprint and the
command line) is done; the app's Output group and its panel are the next part
and are not done yet. No program a job already posts moves. · **Milestone:**
0.15.0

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

## What was considered

- **An Output inside each setup.** It keeps one machine per setup, which is
  what was to be undone, and a setup cut on two machines would be written
  twice over.
- **Comparing with the file on disk.** Whether a program is current is about
  the job, not about a file someone may have moved, edited or deleted; and a
  file written by another build differs in its build line alone.
- **The indicator kept for a session only.** Tomorrow it would say nothing;
  recorded in the job, it is still green if nothing changed.
- **The machine left on the setup.** Then an NC program on another machine
  would post a run made for the wrong one: the nose and the machine's speeds
  change the moves.
- **Sharing passes between machines** where no operation depends on the
  machine (holder mode Off, no feed from the cut). Left until it is measured:
  a setup cut on two machines is generated twice.

## Not solved

- **Tool numbers per machine.** Tool numbers stay the job's, one for each
  tool; a tool table per machine is a design of its own.
- **A folder that differs between computers.** An NC program's folder is
  relative to the job or absolute; a job shared between computers whose
  folders differ needs one relative to it.
- **The app** (handover B): the Output group in the tree with each NC
  program's indicator, its panel, its edits and undo, posting automatically,
  and results kept for each machine. Until then the app shows a setup as
  generated for the machine of the first NC program that writes it, its Post
  tab edits that NC program, and Post… and Post all… write each setup through
  it into the folder asked for, recording nothing.

Amends [0074](0074-one-program-for-a-setup.md) (one file or one for each
operation is an NC program's `files`, not a setup's `programs`) and
[0055](0055-a-library-of-machines.md) (a machine is chosen for an NC program,
not a setup).
