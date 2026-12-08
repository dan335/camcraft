# 0082 — Results as data, and pictures without a window

**Status:** built, 2026-12-06, as the owner asked that day: a program or an
agent can read what a run found without reading prose, and see a setup
without opening the app.

## What was wanted

Two things on the command line, for anything that drives camcraft without a
person reading its log:

1. What a command found as structured data: every check, every operation's
   figures, every NC program written or not, and an error that stops it.
2. A picture of a setup made with no window and no graphics card, so a run on
   a server, in a test or by an agent can be looked at. Until now each person
   working on camcraft wrote a throwaway script to see a toolpath.

## What was decided

### One document, built from types

`camcraft job`, `post` and `compare` take `--json`. With it, standard output
holds one JSON document and nothing else; what the commands log for people
goes to standard error as before, and the exit status is unchanged. `compare`
puts its comparison in the document in place of its table.

The document is built in the session crate (`camcraft_session::report`) from
typed structs that serde writes, not by formatting text in the command line,
so the app or a server that runs a job can give the same document. Its keys
are held by a test (`report/tests.rs` against `report/keys.txt`): a key added,
taken away or renamed is a decision, made by writing that list anew. The
document carries a `format` number of its own, 1, raised when a key changes
meaning or goes.

Rules the document keeps:

- Every length in millimetres, time in seconds and volume in cubic
  millimetres, whatever the job's unit, the unit in the key's name (`_mm`,
  `_s`, `_mm3`). Points in the setup's frame, from its work zero, as its
  programs are.
- No key is ever left out: a figure a run does not have is `null`.
- Figures are not rounded: each is as the run worked it out, to the last
  digit a 64-bit float holds, so a program reading them gets what the checks
  judged, and rounding is the reader's to choose.
- No path of the computer it ran on that the user did not give: a file of the
  job's own is named from the job's folder, with `/` between folders on every
  system; the job file as it was given.
- Nothing differs between two computers for the same job but the paths and
  `threads`, the one figure of the computer and not the job, and the run's
  notes for people, which say it too. The figures are the run's own, so they
  differ between Windows and Linux exactly where the programs do (decision
  0043 and the golden tests say which).
- An NC program's post is read in one place (`report::post_of`), so when the
  post moves from the NC program to the machine the document follows with
  one line.

What the tool met along each path (the chips, the sense measures the app's
Analyze tab and CC241 to CC246 read) is in it only where the run read it:
with `--chips` on the command line, as the text has it. The figures are
worked out from the run as the app works its own out (the path planned on the
machine, the chips, the sense), not kept on the run, so a run that is not
asked for a document costs nothing more.

### A picture drawn by camcraft's own code

`camcraft picture JOB -o OUT.png` runs a setup as `job` does and draws it: the
material after an operation (`--operation`) or the whole setup, the part, the
paths up to it and the stock's box (`--show`), seen square-on from above or a
side, or from above the front right corner (`--view`), or from underneath
(`--below`, with `top` and `iso`), fitted to everything or to the part
(`--fit`), at a size in pixels (`--size`).

It is drawn in software in the command-line crate, which does not depend on
the app's crate: an orthographic picture needs only a depth for every pixel.
The material is drawn column by column of the simulator's grid, each piece of
material in a column (`Stock::intervals`, so what lies beneath a top shows),
its top, its bottom, and its sides where the column beside it holds no
material at that height: a hollow cut from the other side shows from below.
Each column's top is coloured by the verifier's own judgement of it, through
the part's lookup the verdict counts by and `classify`: left over above the
part in yellow, cut into it in magenta, and as it should be in grey. No second
rule is written. Shapes read by light from above the eye's right, a darkening
with distance, and a darker line wherever what is seen steps away. Paths,
and the stock's box, are hidden where the material or the part stands in
front of them by more than half a millimetre, so a line along a face it lies
on still shows; from straight above, every path is seen. The box was first
drawn over everything, and its far edges then crossed the part.

The legend names the job file (its name alone), the setup, the machine, what
is drawn and from where, each colour shown, and a scale bar of a round number
of millimetres. Its words are drawn with a small bitmap font of camcraft's
own, five pixels wide and up to nine high, lower case, digits and a few
marks; a capital is drawn as its small letter. The PNG is written with the `png` crate, already in
the tree for the app, under MIT or Apache-2.0.

The picture is drawn on one thread, in a fixed order, so the same run gives
the same bytes on one thread as on eight. Two tests hold it, each checking
the run says it worked on the threads it was given, and
`scripts/determinism.txt` names them; the determinism gate reads a test of a
crate's test file by the file and the test, as the test gate's log names no
test file's crate. Between Windows
and Linux it can differ in two ways: where the run's own figures differ, as
the programs can, and where an arc is drawn, its chords being worked out with
the system's sine and cosine as the simulator's are, which may round
differently in the last bit and so, rarely, light a pixel beside the other's.
The rest of the drawing is the same arithmetic on both: no other sine,
cosine or power of a float is in it.

CONTRIBUTING.md says this command is the way to look at a toolpath while
working on camcraft.

## Not done

- No picture of the tool, the holder or a playhead: a still of the material
  and the paths only.
- Words other than the font's letters, digits and marks are drawn as `?`.
- The picture does not draw the material under the tops in a colour of its
  own; a hollow reads by its shading and edges.
