# 0101 — The program says where its work zero is

**Status:** decided, 2026-12-11, the owner's approval ("yes, add it"). Built
in the post. Every posted program moves: two comment lines under its header,
nothing else. · **Milestone:** unreleased

## Question

The owner's older jobs are zeroed on the stock's top. A new setup is now
zeroed on the stock's bottom, on the bed (2026-12-11). A program zeroed on
the top and touched off on the bed cuts a stock's thickness too deep, into
the stock and the bed. The other way round, it cuts in the air. Nothing in a
program said which it was. The operator at the machine had only the job file
to go by, and it is not at the machine.

## What was known

- A program holds one setup and one work offset. Its header is the profile's:
  the program's name, the build that posted it, then the modes.
- A setup says where its zero is: a point of its stock's box or its models'
  box, the model's own zero, or a point picked on a model, each moved by an
  offset.
- Every built-in profile writes comments in round brackets. The Centroid
  profiles write them in capitals and keep only letters, digits and ` .,=_-`.
  A profile must give a comment's opener, so no profile writes none. Each
  comment is cleaned as it is written: its delimiters become `[` and `]`, a
  control character a space.
- No profile assumes a longest line: the program's name, an operation's
  name and a tool's comment are written whole.

## The decision

- **Under the header, before the first operation, one line says where the
  zero is and on which offset**: `(Work zero G54: stock, front left corner,
  bottom)`. The place first, in the words the app uses for it, short enough
  to read at a glance: the box (`stock`, `models' box`), where across it (a
  corner, the middle of an edge, the centre) and where up it (`top`,
  `halfway up`, `bottom`); `the model's own zero`; or the kind of point
  picked and the model's name (`a corner of model bracket`). An offset
  follows in the program's unit: `, moved X1.5 Y0 Z-2 mm`. Plain words for
  the man at the machine: `stock` for the block, `bed` for the table under
  it, and no bracket inside the text, so a model's name is written without
  any it has (`jig (left)` as `jig left`), where any other comment would
  have the profile's stand-in. The model's own zero and a picked point, which
  no box names, say how far the zero is from the stock's front left corner:
  `, X12.5 Y8 mm from the stock's front left corner`. It is exact: the run
  holds the stock's blocks measured from the zero.
- **A second line says where Z0 is against the stock, in figures**, whatever
  kind the zero is: the place line alone said nothing to touch off on for
  the model's own zero, which most of the owner's older jobs have, and
  those are the jobs the mistake is likely in. `Z0 is on the bed, under the
  stock. Touch off Z on the bed.`; `Z0 is the top of the stock, 20 mm above
  the bed. Touch off Z on the top of the stock.`; between, `Z0 is 16.8 mm
  above the bed and 3.2 mm below the top of the stock.`, both figures and
  no instruction, so it can be set from either; above the top or below the
  bottom in the same form. On a face means within the tolerance the job
  posts at; the figures are in the program's unit, to its coordinates'
  places. Two lines, not three: the touch-off goes with where Z0 is.
- **Blocks of other heights**, as places on a sheet or a setup starting
  from another can have: the highest top is named `the top of the highest
  stock`, and where the bottoms differ, `the bottom of the lowest stock`
  takes the bed's place, as not every block then stands on it. Each is
  true of the setup and says which block it means; a figure against one
  block alone would not be.
- **It is the post's.** The setup gives the facts (`ProgramSpec::work_zero`);
  the post words them and writes them as its own comments
  (`camcraft_post::work_zero`). No path changes. A program of several
  operations says it again before one cut at another offset or zero; no
  posting makes one today.
- **Every built-in profile's revision is raised.** What each writes for the
  same path has changed, so a setup posted by an earlier build reads as out
  of date and is posted again with the lines.

## Result

Every held program moved by the two lines, on Windows and on Linux, and by
nothing else: compared line by line with the same 66 programs posted before,
every other line is the same.

## What is not done

- The words are English only, as every comment camcraft writes is.
- A model's name with a letter outside ASCII is written as it is, except in
  the Centroid profiles, which leave it out, as for every other comment.
