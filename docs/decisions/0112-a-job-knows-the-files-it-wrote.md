# 0112 — A job knows the files it wrote

**Status:** built on branch `posted-files`, 2026-12-16, from the
coordinator's brief; **awaiting the owner's word**. It overturns a point the
owner settled in [0075](0075-nc-programs.md): that whether a program is
current is about the job and never about the file on disk. That part of 0075
is superseded by this record if the owner agrees; the rest of 0075 stands.
No program text moves and no golden hash changes.

## Question

A bug hunt of release 0.24.0 found two faults with one root.

**Two jobs in one folder took each other's programs.** Every new job has a
setup named `Setup 1` and one NC program that writes one file for the setup
into the job file's own folder. So two jobs saved in one folder both write
`Setup-1.nc`, and so does a job saved under a new name beside the one it was
copied from. Posting the second job wrote over the first job's program with
no word. Where the first job wrote one file for each tool, posting the second
removed those files, because a posting removed every program camcraft had
written that was named as its setup's are. The first job still showed as up
to date, because its dot compared the job with a fingerprint recorded in the
job and never looked at the file. The operator would then run another job's
program under the first job's green dot.

**A job posted from changes that were not saved reopened green.** Posting
writes the files at once, but the record of it went only into the job in
memory. Posted from unsaved changes and closed without saving (with *Post
automatically* on, trying a change is enough), the job file still held the
earlier record and matched it, while the program on disk was the changed
job's.

In both, what the job said it had posted was never tied to the files. 0075
rejected comparing with the file on disk because a person may move, edit or
delete a file, and that is not the job's business. It did not weigh that
camcraft itself replaces and deletes these files, on behalf of another job
or of a state of this job that was thrown away.

## What is decided

**A job records each file it writes.** When an NC program writes a setup's
files, its entry for the setup records each one beside `posted`: the file's
name in the NC program's folder, and the SHA-256 of the bytes written.

```toml
[[output.setup.posted_file]]
name = "Setup-1.nc"
content = "c41b…"
```

The hash is of the file as written, the line naming the build included. The
golden hashes leave that line out because they ask whether two builds write
the same program. This record asks something else: whether the file in the
folder is the file this job wrote. Any build answers that by reading the
file, whichever build wrote it, and leaving the build line out would need
the post profile at hand every time to find the line. Whether the job still
makes what it wrote stays the fingerprint's question, which already leaves
the build out.

**An NC program is up to date only where its files are the ones it wrote.**
Where the job is as it was posted but a recorded file is missing, or holds
something else, the NC program is not current. The app says *Not on disk* or
*Changed on disk*, with the file's name, in the error colour. `camcraft job`
warns of it as it reads the job, and its JSON report says where each NC
program stands (`standing`, `not_as_posted`). An NC program that is out of
date by the job says that, as before: it is posted again whatever its files
hold, and posting says what is in the way.

The files are read by the worker, never on the window's thread: when a job
is opened, when what it records changes, and when the window comes back to
the front. A file is read again only where its size or date has changed
since it was last read. Until the files have been looked at the dot is *Not
known yet*, as it is while a model loads, and never green. Right after a
posting the files are taken as written, having just been.

**Posting writes over a file only where it is this job's own.** A file where
a program goes is the job's own where the job records writing it and it
still holds what was recorded. A file that already holds exactly what would
be written is not in the way either, since writing it changes nothing. Any
other file is in the way, and is one of three things, which the person is
told:

- it has changed since this job wrote it (another job wrote over it, this
  job did from changes that were not saved, or someone edited it);
- it is a program camcraft wrote that this job has no record of (another
  job's, most likely);
- it is a file camcraft did not write.

In the app, Post asks, naming each file and what it is, and replaces only on
the person's word. If a file comes to be in the way after the question was
put, nothing is written. On the command line `--post` refuses, naming each
file, and `--replace` writes over them. The check is made before the run
where the names can be told, so a file in the way does not cost a run, and
again when the programs are rendered. `--force` keeps its meaning (write
although a check failed).

***Post automatically* never replaces such a file and never asks.** It stops
for that NC program, says why in the log and on the NC program's panel, and
does not try again by itself until the NC program is posted by hand or its
folder or file names change. Its other NC programs go on. An NC program
whose job is as posted but whose files are missing or changed is not posted
by itself either: the dot says so and the person chooses.

**A posting removes only files the job recorded and that are still as
written.** A recorded file the posting no longer writes is removed where it
holds what was recorded. One that holds something else is left, and the log
says so. Nothing else is looked at.

**A job saved as another file has posted nothing.** Save As to another name
or folder starts a new job file. The file it was copied from keeps its
record; the new one records nothing, shows *Not posted yet*, and its first
posting asks before a program of the job it was copied from is replaced.
Saving to its own file keeps the record. Before, the copy carried `posted`
and showed green beside programs that were the other job's, or in a folder
that held none.

**Closing a job that has posted since it was saved says so.** The question
"Save changes?" adds that the job will not know those programs as its own
if it is closed without saving. If it is closed anyway, it reopens as
*Changed on disk*.

### Jobs saved by 0.24.0 or earlier

Such a job has `posted` and no files recorded. Its owner must not be asked
about his own programs when he posts it again. The rule:

- An NC program's setup with `posted` and no `posted_file` is taken, once,
  to have written the programs camcraft wrote that are named as it names its
  own: the rule every posting followed before. Its next posting writes over
  them and removes the ones it no longer writes without asking, and records
  its files. From then on the record decides.
- Until then nothing is known of its files, so it stands by the job alone,
  as it did.
- A setup never posted has written nothing: any file where its program goes
  is in the way.

So the two faults stay possible once more for a job from 0.24.0 until it is
posted with this build, and a file named as its program that camcraft did
not write is no longer replaced without asking. `posted_file` given empty
(`posted_file = []`) says a posting wrote no file, which is not the same as
no record.

### The job format

`posted_file` is a key a file may leave out, and leaving it out reads as
files did before it, so by [0047](0047-a-saved-job-keeps-its-meaning.md) it
needs no new format: format 5's defaults are recorded again with the key.
0.24.0 and the builds before it refuse a job file that holds the key, as
they do any key they do not know.

### Into another folder

`camcraft job --out DIR` writes into a folder named on the command line and
records nothing, so nothing there can be shown to be this job's. It writes
over what is there, as it did, and removes nothing. A program camcraft wrote
that is named as a setup's are and is no longer written is left, with a
warning naming it. A check that fired on every second run of `--out` would
teach people to pass `--replace` always, `--post` included, where it
matters.

## What was considered

- **Leaving the dot to the job alone, and only guarding the writing.** The
  dot would still be green over a file deleted or replaced by an older
  build, by `--out` into the same folder, or by hand.
- **The job's name in the program's head or in the default file name.** It
  would let a file say whose it is, and would end the clash of names at its
  root. It moves program text or the names of programs already posted, so it
  is not done here; it is left for the owner (below).
- **Saving the job file when it is posted.** That would write unsaved
  changes the person has not asked to save.
- **A record file in the folder**, saying which job wrote which program. It
  would settle whose a file is between jobs copied outside the app, but
  leaves a file of camcraft's in a folder that goes to the machine.
- **Comparing the file with what the job would write now.** That needs a
  run, and differs by the build line between builds.
- **Refusing `--out` as `--post` is refused.** See above.

## Not solved

- **Two copies of one job file made outside the app** both carry the same
  record. The first to post again writes over the shared program without
  asking; the other then shows *Changed on disk*, and is asked. The standing
  is true; the writing over is not prevented. A job would need an identity
  of its own to tell them apart.
- **A job's programs still clash by name with another job's in one
  folder.** Posting now asks instead of writing over, but two new jobs in a
  folder still both want `Setup-1.nc`. Naming a new job's files after the
  job, or a folder for each job, would end it; either changes names people
  already have. (New setups are, since
  [decision 0136](0136-machines-and-their-programs.md).)
- **An NC program whose folder changes** leaves its old files where they
  were: they are looked for in the folder it has now, so it shows *Not on
  disk*, which is true, and the old ones are not removed.
- **A job from 0.24.0 opened and never posted again** is not protected (the
  rule above).

Supersedes, in [0075](0075-nc-programs.md): "The dot is of the job as it is
loaded, not of the files on disk", "An NC program replaces its own files
without asking" as far as whose a file is was taken from its name, and, under
*What was considered*, "Comparing with the file on disk". 0075's reasons
against watching model files stand: no model is read again while its job is
open.
