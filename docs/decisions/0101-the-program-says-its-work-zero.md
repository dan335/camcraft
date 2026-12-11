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
  have the profile's stand-in.
- **Where Z is zeroed on the stock's bottom or top, a second line says what
  to do**: `(Touch off Z on the bed.)` or `(Touch off Z on the top of the
  stock.)`, with `and set Z0 2 mm above it` where the offset moves Z. Two
  lines, not one: the first says what is so, the second what to do, and the
  mistake this is for is done with the hand, at the touch-off. Elsewhere, a
  zero halfway up or on the models' box or a model, there is no one surface
  to name, and the first line is all.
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
nothing else: compared line by line with the same programs posted before,
every other line is the same.

## What is not done

- The words are English only, as every comment camcraft writes is.
- A model's name with a letter outside ASCII is written as it is, except in
  the Centroid profiles, which leave it out, as for every other comment.
