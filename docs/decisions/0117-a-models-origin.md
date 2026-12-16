# 0117 — A model's origin, and Face up and Face down on the model

**Status:** decided by the owner, 2026-12-16, built on branch
`live-models`. It adds to [decision 0099](0099-how-a-model-reads-its-file.md)
(how a model reads its file); the rest of 0099 stands. No program held
before it moved.

## Question

The owner laid two models from one design file in a layout. Both said
Position 0, 0, 0 while they stood far apart. Position is where the file's
origin goes, and the design file had drawn each part far from its own
origin, so 0, 0, 0 put each where the file had it. He asked to be able to
set a model's origin, starting where the file has it, and in his case to
snap it to a corner. He also asked for the Face up and Face down buttons a
layout's model has on the model's own panel under Models.

## What was known

- A model already says how its file is read: an STL's units, and its own
  turn and scale about the file's origin (decision 0099). Every layout that
  uses the model gets them.
- Where a part of a layout stands is `Transform::matrix() ×
  ModelDef::matrix()` from the file's coordinates: the model scaled and
  turned about the file's origin, then scaled, turned and moved by the
  part's transform, so the file's origin goes to the part's Position and
  the layout's rotation turns the model about it. A fixture made from a
  model is placed the same way.
- Every pick on a model (a face, an edge, a work zero's point) keeps its
  point in the file's coordinates, and is found through the body's
  placement, so picks follow a model however it is turned.
- A setup's work zero already names a point of a box (`box-point`, with
  `min`, `center` or `max` along X, Y and Z) and a point picked on a model
  (a corner, a round edge's centre, an edge's middle).

## The decision

### A model may have an origin

`[[model]]` gains `origin`. Left out, the model's origin is where its file
has it: exactly what a job meant before, so no saved job and no held
program moves. Set, the model is moved so that point is at 0, 0, 0, after
its own turn and scale. It takes one of two forms, reusing the work zero's
words:

- `origin = { kind = "box-point", x = "min", y = "min", z = "min" }`: a
  point of the model's own box, as the model stands after its turn and
  scale: a corner, the middle of an edge or a face, or the centre. It stays
  right when the model is turned, scaled, or its file changes.
- `origin = { kind = "point", snap = "vertex", index = 12, at = [x, y, z] }`:
  a point picked on the model, `at` in the file's coordinates, as every pick
  is, so it follows the model's turn and scale. `index` is the vertex's
  number when it was picked; `at` is what it is.

The whole placing from the file's coordinates is now `Transform::matrix() ×
T(−o) × ModelDef::matrix()`, where `o` is the origin after the model's own
turn and scale (`ModelDef::own`). So a layout's Position says where the
model's origin goes, and a layout's rotation turns the model about its
origin, which stays at its Position. One function works the placing out
(`ModelDef::own`), and everything that places a model from its file uses
it: loading a model, turning it again in the app, and a fixture made from a
model.

### Picks stay right

Nothing picked on a model changes when its origin is set or moved. A pick's
point is in the file's coordinates and is found through the body's
placement, which now includes the move to the origin, so a face, an edge or
a work zero's point picked on the model is the same place on the model
before and after. A test holds it: a vertex picked on a model is found at
the same vertex, and where it stands moves by exactly the origin's move.

### On the model's panel

- An **Origin** row reads *As in its file*, with where the file's zero is
  on the model, until it is set, and ↺ beside it puts it back. Under it,
  **On its box** is the box-point picker the work zero uses, its nine
  points from above and *Top*, *Middle* and *Bottom*, which sets the origin
  to that point of the model's box; **On the model** is *Pick a corner…*,
  which waits for a click on the model in the view and takes the corner
  nearest where the click landed, through the picking the app already has
  (a slot that takes corners alone). While a model is selected, the view
  marks its origin with a dot on each copy shown.
- **Face up…** and **Face down…** wait for a click on a flat face of the
  model and set the model's own rotation so that face points up, or down
  onto the table, as a layout's model's buttons set the part's.

### Splitting a model with an origin

A model split into its file's bodies gives each part its settings. A point
picked on it is the same point for each part, so the parts still sit
together. A point of its box is not: each part would take it from a box of
its own. Splitting a model whose origin is on its box is refused, saying
to set its origin back to its file's first.

## Set aside

- **A position of the model's own.** Decision 0099 kept position off the
  model so one place holds where a model stands. An origin is not a
  position: it says which point of the model is its zero, and the layout
  still says where that point goes.
- **An origin anywhere, typed as numbers.** A corner or a box point is what
  the owner asked for and what a person can choose without measuring. An
  offset from it can come later if it is asked for.

## Tests

- `camcraft-core` (`a_models_origin_goes_to_its_zero`): `ModelDef::own`
  puts a box point and a picked point at 0, 0, 0 after the turn and scale;
  left out, nothing is moved or written; a point that is no number is
  refused.
- `camcraft-session` (`picks_stay_on_the_model_whatever_its_origin`): a
  corner and a face picked as drawn are found, the same corner and the same
  face, where the model has them, with no origin, two points of its box and the corner
  itself as its origin, the corner then at 0, 0, 0.
- The held job `fixtures/jobs/model-origin-corner.camcraft`: a model whose
  origin is its box's front-left bottom corner, laid at a position in a
  layout, its program held by its hash.
