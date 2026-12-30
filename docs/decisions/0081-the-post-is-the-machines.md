# 0081 — The post is the machine's

**Status:** decided by the owner, 2026-12-06; built the same day: the job
format (format 3), the run, posting, the fingerprint, the machine library, the
command line and the app. No program a job already posts moves.
· **Milestone:** 0.18.0

*Superseded in part 2026-12-29* by
[decision 0135](0135-an-nc-program-is-added-by-its-machine.md): a new job has no
placeholder machine, and an NC program is named after its machine.

Supersedes the part of [decision 0075](0075-nc-programs.md) that put the post
processor on the NC program and let an NC program name no machine.

## Question

Decision 0075 put everything about a particular machine in an NC program: its
post, its machine, its work offsets, its folder. The post is the one of these
that is not the NC program's at all: it is the controller's, and the
controller is the machine's. Two NC programs on one router could post for two
controllers, and a router chosen from the machine library said nothing of
what drives it, so every new NC program had to be told again. Where does the
post live?

## What is decided

**The post is the machine's.** A machine (`[machines.<name>]`, in a job and in
the machine library alike) has `post`, a built-in name or a profile file,
meaning what an NC program's `post` meant; left out, `masso`, and not written
when it is that.

**An NC program names its machine, always.** `[[output]]` has `machine`, one of
the job's machines, and no `post`; there is no alias. A setup no NC program
writes still runs for no machine.

```toml
[[output]]
name = "masso"
machine = "router"      # required: one of [machines.*]

[machines.router]
post = "grbl"           # a built-in name or a profile file; default masso
```

**A machine that says nothing but its post is no machine** to a run, its
checks and its programs: nothing holds a tool but its own holder, nothing says
how it moves. That is what an NC program on no machine was, and what a job
read from format 2 keeps where its NC program named none.

### Format 3, one step from format 2

Each NC program of a format-2 job, in order:

- **names a machine, and is the first to, or posts as the first did:** the
  machine takes the NC program's post.
- **names a machine another NC program posts differently on:** it is put on a
  copy of the machine, named `<machine> (<post>)` (the post a profile file's
  name without folder or extension; numbered where that is taken), carrying
  its post. NC programs on the same machine with the same post share one copy.
- **names no machine:** the job gains a machine named after its post
  (`masso`, `grbl`, `mine` for `mine.toml`; numbered where taken) that says
  only its post (an empty table where the post is the default), and the NC
  program names it. NC programs of one post share it.

A machine that names a library machine (`id`) keeps the id only where it posts
the default, `masso`: a library machine saved before this step has no post and
so posts the default, and a job's copy that posts otherwise is no longer that
machine. Kept, the app would follow the library and change the job's post;
and a machine and its copy could both claim one library machine. So where the
original posts otherwise and its copy posts the default, the copy has the id.

Every program a format-2 job posts is posted byte for byte the same after the
step (the session's `a_format_two_job_posts_as_it_did` test holds three
programs camcraft 0.16.1 posted). The fixtures in `fixtures/jobs/` stay in
their formats and go through the step each time they are read; the two
examples are written in format 3.

### The fingerprint

What an NC program records as posted is held to the same text as before where
it can be:

- a machine that says only its post fingerprints as no machine, as an NC
  program that named none did, whatever the machine is called;
- any other machine is taken by its name and what it is, but for its id and
  its post; the post is taken as the post, as before.

So a format-2 job that recorded what it posted reads as posted after the step,
but for an NC program put on a copy of its machine: the copy is another
machine by name, and reads out of date once, though it posts the same bytes.
Dropping the machine's name from the fingerprint would have spared that, and
put every NC program on a named machine out of date instead.

### A profile file

In a job, a machine's profile file is found from the job file's folder, as an
NC program's was, and moves with it when the job is saved elsewhere. In the
machine library it is found from the library file's folder, where it is
expected to be kept, or by where it is on the computer. The library holds it,
read, by where it is on the computer, and writes one in its own folder from
there again, so a library and its profiles move together.

- **Taken into a job:** the job's copy names the file by where it is on the
  computer, as the library has it; saving the job elsewhere leaves that alone.
- **Added to the library from a job:** a file the job named from its folder is
  named by where it is, in the library and in the job's copy, which are then
  the same.

### The machine library and the built-in machines

A library machine saved before has no post, and is read as posting `masso`.
The built-in machines are spindles and tool changers, which say nothing of the
controller that drives the machine they are on, so each posts `masso`; a
machine copied out of one is given its own. (Since 2026-12-07 one built-in
machine is a whole mill sold with one control, and posts for it,
`cutcontrol`: decision 0083.)

A job's machine with no id is linked to the library machine of its name when
the job is opened (decision 0077) only where the two post alike: followed, the
job's would take the library's post, and opening a job is not to turn its
programs into another controller's. Refused, the app says why.

How the app shows a job's machine that differs from its library machine only
by a post the step gave it: it cannot, because the step takes the id off such
a machine. The job's copy shows as the job's own, not from the library, with
*Add to machine library* beside it (since 2026-12-07 *Open machine library*,
decision 0077's amendment); choosing the library machine again, once it is
given the post, makes the job follow it.

### A new job, and the app

A new job has one machine, **My machine**, which says only that it posts
`masso`, and one NC program, `masso`, on it. The name is the machine's, not the
controller's, so it stays true when the post is changed.

The NC program's panel has no post field: Machine is the first row, chosen
from the job's machines, the person's and the System ones, never empty; the
post shows beside it, read-only, with where to change it. An NC program added
is put on the machine of the job's first, or, in a job with none, on a new
*My machine*; it is named after that machine's post.

The machine library's editor has the post on General: a built-in from the
list, or *File…* for a profile of the person's own. Jobs that follow the
machine follow its post, and their NC programs on it go out of date; NC
programs on other machines do not.

The app has no way to remove a job's machine: a machine leaves a job only with
the job, and deleting a library machine leaves the copies jobs took. So no NC
program can be left naming a machine the job does not have from the app; a
file edited by hand that does is refused when read, naming both.

## What it costs

- A format-2 NC program put on a copy of its machine reads out of date once.
- Two NC programs on two machines that each say only their post are two runs
  of a setup, where two NC programs on no machine, each with its own post,
  were one. They cut the same; the app takes from the first run every path
  the machine cannot change, and the rest is worked out again.
- A GRBL user's new job starts on *My machine* posting `masso`, as it started
  posting `masso` before. The post is changed in the machine library, on a
  machine of their own, chosen once for each job.
